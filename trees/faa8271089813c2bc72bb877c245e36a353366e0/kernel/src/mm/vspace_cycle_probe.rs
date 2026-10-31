//! # LANE-09 vspace create→map→destroy PMM-conservation probe
//!
//! Feature `lane09-vspace-cycle-probe` (default OFF — production boots
//! carry no probe code). QEMU gate:
//!   tools/ci-boot-smoke.ps1 -Markers lane09-vspace-cycle `
//!       -KernelFeatures lane09-vspace-cycle-probe
//!
//! ## What it proves
//!
//! The lane's PMM-side leak audit traced `SYS_VSPACE_DESTROY` (=70)
//! and the pending-exit/orphan reclaim paths into
//! `destroy_vspace_reclaim`: the user-half walk frees every
//! non-cap-owned leaf frame, every intermediate table, and the PML4
//! itself — so a create→map→destroy cycle must return the PMM
//! free-frame counter to its baseline EXACTLY. If it did not, every
//! agent kill + re-run would bleed page-table frames until the pool
//! ran dry — the real usability bug class.
//!
//! The exact-equality assertion detects BOTH failure directions:
//!
//!   * drift DOWN — a leaf or table frame the walk forgot to free
//!     (the leak);
//!   * drift UP — a frame the walk freed that the cycle never
//!     allocated: a kernel-owned shared page wrongly reclaimed (the
//!     gcp-exec mailbox over-free closed this round — that frame is
//!     mapped into EVERY VSpace a `gcp-serial,gcp-exec` build creates
//!     but is never vspace-allocated, so each destroy donated one
//!     frame to the pool while the PTE stayed live in every other
//!     address space).
//!
//! ## Shape
//!
//! `CYCLES` rounds through the REAL `create_new_vspace` (the
//! `SYS_VSPACE_CREATE` primitive — its telemetry/GCP shared-leaf arms
//! armed exactly as a production spawn sees them), `map_page` for
//! `LEAVES` fresh order-0 leaves, and `destroy_vspace`. Even-numbered
//! cycles additionally `register_vspace` so the record-release path
//! runs, not just the unregistered-rollback path. All frees happen
//! inside the real reclaim walk; the probe holds nothing across a
//! cycle, so the post-cycle `free_frames` read is the honest
//! before/after counter the audit asks for.
//!
//! Placement in `main.rs`: after `init_telemetry_page` AND
//! `gcp_exec_mbox::init` — the shared-leaf arms are armed-or-absent
//! exactly as a production spawn sees them; PMM and the Direct
//! Physical Map are live, the boot CPU is the only thread, PIC/timer
//! IRQs unarmed. `shared-mbox=` reports the mailbox frame the build
//! carries (`0` on feature-off builds) so a gcp-gate serial log shows
//! the armed shared leaf whose retention the flat counter proves.
//!
//! ## Marker chain (ordered; `verdict=FAIL` is a global reject marker)
//!
//! ```text
//! [LANE09] vspace-cycle: begin baseline=<F> largest-order=<L> shared-mbox=<0x0|phys>
//! [LANE09] vspace-cycle: cycle=<i> registered=<0|1> leaves=<K> tables=<T> post=<F>
//!   … ×CYCLES
//! [LANE09] vspace-cycle: cycles=<N> leaf-frees=<Σ> table-frees=<Σ> drift=0 consistent=yes
//! [LANE09] vspace-cycle: verdict=PASS
//! ```

use super::address::VirtAddr;
use super::pmm::PMM;
use super::vmm::{self, PageFlags, PageTableManager};
use crate::cap::capability::OWNER_ROOT_NONE;

/// Cycle count. Small enough to sit inside the QEMU boot window, large
/// enough that a per-cycle ±1-frame drift is unambiguous — and the same
/// order as the spawn cycles the init-side probes drive.
const CYCLES: usize = 8;

/// Leaf pages mapped per cycle (consecutive VAs — one PT plus the
/// telemetry arm's own PT/PD/PDPT, all walked+freed by the destroy).
const LEAVES: usize = 6;

/// User-half VA the leaf window maps at — same family as the A1
/// self-test's `MAP_BASE`; far from the telemetry/GCP shared VAs.
const MAP_BASE: u64 = 0x0000_5000_0000;

/// Run the conservation proof once. Never panics: every expectation is
/// funnelled into the `verdict` print — a `FAIL` verdict (or a missing
/// marker) is how the gate reads structural failure.
pub fn run() {
    let mut problems: u32 = 0;

    let (baseline, baseline_largest) = {
        let mut pmm = PMM.lock();
        (
            pmm.free_frames(),
            pmm.largest_free_order().map_or(-1i64, |o| o as i64),
        )
    };
    let mbox = crate::gcp_exec_mbox::phys_frame();
    crate::serial_println!(
        "[LANE09] vspace-cycle: begin baseline={} largest-order={} shared-mbox={:#x}",
        baseline,
        baseline_largest,
        mbox
    );

    let mut total_leaf_frees = 0usize;
    let mut total_table_frees = 0usize;
    let mut drift: i64 = 0;

    for i in 0..CYCLES {
        // Alternate the registered and unregistered destroy paths —
        // production exercises both (SYS_VSPACE_CREATE registers;
        // create-internal rollbacks destroy unregistered).
        let registered = i % 2 == 0;

        let Some(root) = vmm::create_new_vspace(None) else {
            problems += 1;
            crate::serial_println!("[LANE09] vspace-cycle: cycle={} create-refused", i);
            break;
        };
        if registered && !vmm::register_vspace(root, OWNER_ROOT_NONE) {
            problems += 1;
            crate::serial_println!("[LANE09] vspace-cycle: cycle={} register-refused", i);
        }

        // Map LEAVES fresh PMM order-0 frames through the real map path.
        // On any map failure the never-linked frame is freed here (the
        // teardown walk cannot reach a PTE that was never installed);
        // the VSpace is still destroyed so the accounting stays honest.
        let mut mapped = 0usize;
        let mut map_ok = true;
        {
            let mut mgr = PageTableManager::new_for_process(root);
            for k in 0..LEAVES {
                let allocated = PMM.lock().allocate(0);
                let Some(frame) = allocated else {
                    map_ok = false;
                    break;
                };
                let va = VirtAddr::new(MAP_BASE + (k as u64) * 4096);
                let flags = PageFlags::PRESENT
                    | PageFlags::USER
                    | PageFlags::WRITABLE
                    | PageFlags::NO_EXECUTE;
                match mgr.map_page(va, frame, flags) {
                    Ok(()) => mapped += 1,
                    Err(vmm::MapError::Refused(_)) => {
                        // Page-table OOM — the leaf PTE was never
                        // installed; the frame is still ours to free.
                        let _ = PMM.lock().free(frame, 0);
                        map_ok = false;
                        break;
                    }
                    Err(vmm::MapError::ShootdownFailed(_)) => {
                        // Fresh, never-scheduled VSpace on the boot CPU —
                        // unreachable; if it ever fired the rolled-back
                        // frame must be RETAINED (R0.1D), never freed.
                        map_ok = false;
                        break;
                    }
                }
            }
        }
        if !map_ok {
            problems += 1;
            crate::serial_println!("[LANE09] vspace-cycle: cycle={} map-failed mapped={}", i, mapped);
        }

        let (leaves, tables) = match vmm::destroy_vspace(root) {
            Ok(report) => (report.leaf_frames, report.table_frames),
            Err(reason) => {
                problems += 1;
                crate::serial_println!(
                    "[LANE09] vspace-cycle: cycle={} destroy-refused reason={}",
                    i,
                    reason
                );
                (0, 0)
            }
        };
        total_leaf_frees += leaves;
        total_table_frees += tables;
        if leaves != mapped {
            problems += 1;
        }
        if registered && vmm::vspace_is_registered(root) {
            // The record must be released with the reclaim — a surviving
            // record means the teardown never completed.
            problems += 1;
        }
        let post = PMM.lock().free_frames();
        drift += post as i64 - baseline as i64;
        crate::serial_println!(
            "[LANE09] vspace-cycle: cycle={} registered={} leaves={} tables={} post={}",
            i,
            if registered { 1 } else { 0 },
            leaves,
            tables,
            post
        );
    }

    // Whole-pool bookkeeping after the cycle storm: free lists must be
    // self-consistent (catches a double-free the counter alone would
    // hide) and the largest satisfiable order must be at least the
    // baseline — coalescing may legitimately improve it.
    let (consistent, recovered_largest) = {
        let mut pmm = PMM.lock();
        (
            pmm.verify_reservations(&[]).is_ok(),
            pmm.largest_free_order().map_or(-1i64, |o| o as i64),
        )
    };
    let expected_leaf_frees = LEAVES * CYCLES;
    if drift != 0 {
        problems += 1;
    }
    if !consistent || recovered_largest < baseline_largest {
        problems += 1;
    }
    crate::serial_println!(
        "[LANE09] vspace-cycle: cycles={} leaf-frees={}/{} table-frees={} drift={} largest-order={} consistent={}",
        CYCLES,
        total_leaf_frees,
        expected_leaf_frees,
        total_table_frees,
        drift,
        recovered_largest,
        if consistent { "yes" } else { "no" }
    );

    if problems == 0 && total_leaf_frees == expected_leaf_frees {
        crate::serial_println!("[LANE09] vspace-cycle: verdict=PASS");
    } else {
        // `verdict=FAIL` sits in $RejectMarkers — the gate fails closed.
        crate::serial_println!("[LANE09] vspace-cycle: verdict=FAIL problems={}", problems);
    }
}
