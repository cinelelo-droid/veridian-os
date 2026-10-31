//! # R0.8 §3.2 — init-facing platform-inventory publication
//!
//! Serializes the claimable subset of the frozen platform inventory into
//! one page and maps it read-only into the SystemManager VSpace at
//! `INVENTORY_MAP_VADDR`. Runs once from `spawn_user_process` — the
//! kernel loader's only directly-loaded process — alongside the
//! telemetry-page mapping. Declarative publication: no query syscall
//! (INV-DD-14).
//!
//! The page is always mapped (the contract's channel exists whether or
//! not an inventory was installed): with no authored inventory the page
//! carries zero records and every claim already resolves
//! `DEVICE_UNKNOWN` — the two fail-closed paths agree.

use crate::mm::address::{DIRECT_MAP_OFFSET, PhysAddr, VirtAddr};
use crate::mm::vmm::{PageFlags, PageTableManager};
use crate::serial_println;
use veridian_shared::inventory::*;

/// Allocate, serialize, and map the inventory page into `vspace`.
pub fn publish(vspace: &mut PageTableManager) {
    let frame = crate::mm::pmm::PMM
        .lock()
        .allocate(0)
        .expect("[INVENTORY] Failed to allocate publication frame");

    let mut page = InventoryPage::new();
    fill(&mut page);

    let page_ptr = (frame.as_u64() + DIRECT_MAP_OFFSET) as *mut InventoryPage;
    unsafe {
        core::ptr::write(page_ptr, page);
    }

    vspace
        .map_page(
            VirtAddr(INVENTORY_MAP_VADDR),
            PhysAddr::new(frame.as_u64()),
            PageFlags::PRESENT | PageFlags::USER,
        )
        .expect("[INVENTORY] Failed to map publication page");
    serial_println!(
        "[INVENTORY] published {} devices + {} authority records at virtual {:#x}",
        page.device_count,
        page.authority_count,
        INVENTORY_MAP_VADDR
    );
}

/// Serialize the authored inventory — only under the topology feature
/// that installs `PHASE2_STATE`. Without it the page stays
/// record-empty, matching the claim path's `DEVICE_UNKNOWN` default.
#[cfg(feature = "r02b-i1-logical-topology")]
fn fill(page: &mut InventoryPage) {
    use crate::platform::device_tree::{
        DECLARED_DEVICE_NAMESPACE, DeviceId, DeviceType,
    };
    use crate::platform::interrupt::InterruptSource;
    use veridian_shared::ddenv::*;

    let Some(state) = crate::platform::wiring::PHASE2_STATE.get() else {
        return;
    };
    let tree = &state.device_tree;

    for device in tree.devices() {
        if page.device_count as usize >= INVENTORY_MAX_DEVICES {
            break;
        }
        // Publish only records a claim target can name: namespace-1
        // platform records, and segment-0 PCI devices (the claim's PCI
        // decode is segment-0 only). Firmware-derived namespace-0
        // platform records are unclaimable bookkeeping.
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
        entry.has_dma_scope = device.resources().dma_scope().is_some() as u8;

        for window in device.resources().mmio_windows() {
            if entry.mmio_count as usize >= INVENTORY_MAX_MMIO {
                break;
            }
            entry.mmio[entry.mmio_count as usize] = InvMmio {
                phys: window.phys(),
                len: window.len(),
            };
            entry.mmio_count += 1;
        }
        for source in device.resources().irq_sources() {
            match *source {
                InterruptSource::LegacyIsaLine { line } => {
                    if entry.irq_count as usize >= INVENTORY_MAX_IRQ {
                        break;
                    }
                    entry.irq_lines[entry.irq_count as usize] = line;
                    entry.irq_count += 1;
                }
                _ => entry.non_isa_irq_count = entry.non_isa_irq_count.saturating_add(1),
            }
        }

        page.devices[page.device_count as usize] = entry;
        page.device_count += 1;
    }

    for record in tree.authority_records() {
        if page.authority_count as usize >= INVENTORY_MAX_AUTHORITIES {
            break;
        }
        page.authorities[page.authority_count as usize] = InvAuthority {
            record_id: record.id(),
            grant_class: record.grant_class().as_u8(),
            _reserved: [0; 7],
        };
        page.authority_count += 1;
    }
}

/// No authored inventory: the page publishes zero records — the same
/// "nothing is claimable" the claim path reports as `DEVICE_UNKNOWN`.
#[cfg(not(feature = "r02b-i1-logical-topology"))]
fn fill(_page: &mut InventoryPage) {}
