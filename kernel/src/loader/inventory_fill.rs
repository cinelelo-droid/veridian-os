//! # R0.8 §3.2 inventory fill — pure serialization core
//!
//! The tree-consuming half of `loader::inventory::fill`, split out so the
//! r01a-host harness pins the exact publication logic by `#[path]` mount
//! (same discipline as `iommu/scope.rs`): a `DeviceTree` in, an
//! `InventoryPage` out — no `PHASE2_STATE`, no MMIO, no allocation.
//!
//! 24.8d (review F-5): overflow is published, never silently dropped.
//! A claimable record that does not fit the page counts into
//! `dropped_devices`/`dropped_authorities`, and a record whose declared
//! MMIO/ISA-IRQ set exceeds the published window sets
//! `InvDevice::overflow`. `resolve()` refuses all of it
//! (`shared/src/inventory.rs`) — the published set must equal the set the
//! kernel's claim path will install.
//!
//! IRQ-vs-install reconciliation: the claim path installs one
//! `Interrupt` cap per declared ISA source it reads off the device-tree
//! record (`cap/space.rs`, owned by another lane), bounded by
//! `MAX_IRQ_SOURCES`. The page's per-record `irq_lines` capacity equals
//! that bound (asserted below), so every source the claim installs is
//! published; the `overflow` bit is the defensive flag for the day the
//! bounds drift. Same tie for MMIO (`MAX_MMIO_WINDOWS`) and authority
//! records (`MAX_AUTHORITY_RECORDS`). The only bound that can bite with
//! today's limits is the 16-record device array against the 512-slot
//! tree — hence `dropped_devices`.

use crate::platform::device_tree::{
    DECLARED_DEVICE_NAMESPACE, DeviceId, DeviceTree, DeviceType, MAX_AUTHORITY_RECORDS,
    MAX_IRQ_SOURCES, MAX_MMIO_WINDOWS,
};
use crate::platform::interrupt::InterruptSource;
use crate::serial_println;
use veridian_shared::ddenv::*;
use veridian_shared::inventory::*;

// The claim installs caps from the tree record, not the page — so the
// page's per-record bounds must cover everything a record can declare,
// or the page under-declares the claimable set.
const _: () = assert!(MAX_IRQ_SOURCES <= INVENTORY_MAX_IRQ);
const _: () = assert!(MAX_MMIO_WINDOWS <= INVENTORY_MAX_MMIO);
const _: () = assert!(MAX_AUTHORITY_RECORDS <= INVENTORY_MAX_AUTHORITIES);

/// Serialize the claimable subset of `tree` into `page`. Pure: reads the
/// tree, writes the page; the caller decides which tree (the frozen
/// `PHASE2_STATE` inventory in production, a synthetic fixture in host
/// pins). Any claimable record that cannot be published is counted —
/// `resolve()` treats a truncated page as unresolvable (fail closed).
pub fn fill_inventory_page<const MAX_DEVICES: usize>(
    page: &mut InventoryPage,
    tree: &DeviceTree<MAX_DEVICES>,
) {
    for device in tree.devices() {
        // Publish only records a claim target can name: namespace-1
        // platform records, and segment-0 PCI devices (the claim's PCI
        // decode is segment-0 only). Firmware-derived namespace-0
        // platform records are unclaimable bookkeeping — they neither
        // publish nor count toward `dropped_devices`.
        let (namespace, device_id) = match device.id() {
            DeviceId::Platform {
                namespace,
                identifier,
            } if namespace == DECLARED_DEVICE_NAMESPACE => (1u8, identifier),
            DeviceId::Pci(bdf) if bdf.segment() == 0 => (
                0u8,
                ((bdf.bus() as u64) << 16)
                    | ((bdf.device() as u64) << 11)
                    | ((bdf.function() as u64) << 8),
            ),
            _ => continue,
        };
        let (class, class_tag) = match device.device_type() {
            DeviceType::Display => (DDENV_CLASS_DISPLAY, 0),
            DeviceType::Storage => (DDENV_CLASS_STORAGE, 0),
            DeviceType::Input => (DDENV_CLASS_INPUT, 0),
            DeviceType::Network => (DDENV_CLASS_NETWORK, 0),
            DeviceType::Serial => (DDENV_CLASS_SERIAL, 0),
            DeviceType::Generic(tag) => (DDENV_CLASS_GENERIC, tag),
        };

        let mut entry = InvDevice::EMPTY;
        entry.device_id = device_id;
        entry.namespace = namespace;
        entry.class = class;
        entry.class_tag = class_tag;
        // A-M38-2 row-13 consumption: `has_dma_scope` publishes the
        // EFFECTIVE verdict — declared AND covered — through the same
        // `dma_scope_installable` join the claim mint runs. A PCI
        // endpoint no registered unit's scope resolves installs no
        // DEVICE_DMA authority, so the page must not count the slot;
        // platform records keep declaration-gated semantics verbatim.
        entry.has_dma_scope = (device.resources().dma_scope().is_some()
            && crate::platform::iommu_wiring::dma_scope_installable(tree, &device.id()))
            as u8;

        for window in device.resources().mmio_windows() {
            if entry.mmio_count as usize >= INVENTORY_MAX_MMIO {
                entry.overflow |= INV_DEV_MMIO_TRUNCATED;
                continue;
            }
            entry.mmio[entry.mmio_count as usize] = InvMmio {
                phys: window.phys(),
                len: window.len(),
            };
            entry.mmio_count += 1;
        }
        for source in device.resources().irq_sources() {
            match source.source() {
                InterruptSource::LegacyIsaLine { line } => {
                    if entry.irq_count as usize >= INVENTORY_MAX_IRQ {
                        entry.overflow |= INV_DEV_IRQ_TRUNCATED;
                        continue;
                    }
                    entry.irq_lines[entry.irq_count as usize] = line;
                    entry.irq_count += 1;
                }
                // plat-wire: an unevidenced (synthetic) entry declares
                // nothing the published count should advertise — only
                // real MSI-class declarations land in `non_isa_irq_count`.
                _ => {
                    if !source.synthetic() {
                        entry.non_isa_irq_count = entry.non_isa_irq_count.saturating_add(1)
                    }
                }
            }
        }

        if page.device_count as usize >= INVENTORY_MAX_DEVICES {
            // Claimable but unpublishable — the header carries the drop
            // count so `resolve()` fails closed instead of resolving a
            // silently truncated subset.
            page.dropped_devices = page.dropped_devices.saturating_add(1);
            continue;
        }
        page.devices[page.device_count as usize] = entry;
        page.device_count += 1;
    }

    for record in tree.authority_records() {
        if page.authority_count as usize >= INVENTORY_MAX_AUTHORITIES {
            page.dropped_authorities = page.dropped_authorities.saturating_add(1);
            continue;
        }
        page.authorities[page.authority_count as usize] = InvAuthority {
            record_id: record.id(),
            grant_class: record.grant_class().as_u8(),
            _reserved: [0; 7],
        };
        page.authority_count += 1;
    }

    if page.dropped_devices != 0 || page.dropped_authorities != 0 {
        serial_println!(
            "[INVENTORY] truncated publication: dropped {} devices + {} authority records (page fails closed)",
            page.dropped_devices,
            page.dropped_authorities
        );
    }
}
