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
///
/// F-LS-4: honest `Err` instead of `.expect` -- the caller unwinds the
/// half-armed spawn (vspace destroyed transaction-completely); on an
/// `Err` the publication frame is already returned to the PMM.
pub fn publish(vspace: &mut PageTableManager) -> Result<(), &'static str> {
    let Some(frame) = crate::mm::pmm::PMM.lock().allocate(0) else {
        return Err("[INVENTORY] publication frame allocation failed");
    };

    let mut page = InventoryPage::new();
    fill(&mut page);

    // A-LO-1-9: same checked-arith discipline as the elf.rs copy legs —
    // a phys base that cannot carry DIRECT_MAP_OFFSET refuses loudly
    // rather than wrapping into a low-half write target.
    let Some(page_ptr) = frame
        .as_u64()
        .checked_add(DIRECT_MAP_OFFSET)
        .map(|v| v as *mut InventoryPage)
    else {
        let _ = crate::mm::pmm::PMM.lock().free(frame, 0);
        return Err("[INVENTORY] frame direct-map overflow");
    };
    // SAFETY: `page_ptr` names the window/frame mapped or bounded above.
    unsafe {
        core::ptr::write(page_ptr, page);
    }

    if vspace
        .map_page(
            VirtAddr(INVENTORY_MAP_VADDR),
            PhysAddr::new(frame.as_u64()),
            // F-LD-2: read-only user data is NX under the tree's
            // n-WAVE5-4 convention — same as loader/mod.rs's
            // telemetry arm; the inventory page is data, never code.
            PageFlags::PRESENT | PageFlags::USER | PageFlags::NO_EXECUTE,
        )
        .is_err()
    {
        let _ = crate::mm::pmm::PMM.lock().free(frame, 0);
        return Err("[INVENTORY] publication page map failed");
    }
    serial_println!(
        "[INVENTORY] published {} devices + {} authority records at virtual {:#x}",
        page.device_count,
        page.authority_count,
        INVENTORY_MAP_VADDR
    );
    Ok(())
}

/// Serialize the authored inventory — only under the topology feature
/// that installs `PHASE2_STATE`. Without it the page stays
/// record-empty, matching the claim path's `DEVICE_UNKNOWN` default.
/// The serialization itself lives in `inventory_fill` — a pure
/// `DeviceTree` -> `InventoryPage` core the r01a-host harness mounts by
/// `#[path]` (24.8d / F-5).
#[cfg(feature = "r02b-i1-logical-topology")]
fn fill(page: &mut InventoryPage) {
    let Some(state) = crate::platform::wiring::PHASE2_STATE.get() else {
        return;
    };
    crate::loader::inventory_fill::fill_inventory_page(page, &state.device_tree);
}

/// No authored inventory: the page publishes zero records — the same
/// "nothing is claimable" the claim path reports as `DEVICE_UNKNOWN`.
#[cfg(not(feature = "r02b-i1-logical-topology"))]
fn fill(_page: &mut InventoryPage) {}
