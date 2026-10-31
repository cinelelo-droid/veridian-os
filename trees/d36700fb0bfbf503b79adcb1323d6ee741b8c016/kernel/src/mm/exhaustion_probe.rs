//! # LANE-09 live frame-exhaustion boundary probe
//!
//! Feature `lane09-frame-exhaustion-probe` (default OFF — production
//! builds carry no probe code). QEMU gate:
//!   tools/ci-boot-smoke.ps1 -Markers lane09-frame-exhaust `
//!       -KernelFeatures lane09-frame-exhaustion-probe
//!
//! The lane's OOM audit left one live gap: physical-memory exhaustion.
//! The spawn-rollback probe proved mid-spawn VSpace reclamation; this
//! probe proves the PMM/frame allocator itself fails BOUNDED under
//! pressure — `allocate` returns `None`, the free-list bookkeeping stays
//! consistent, and the system is alive and fully recovered afterwards.
//!
//! ## Placement
//!
<<<<<<< HEAD
//! Runs once from `main.rs` immediately after `init_telemetry_page`
//! (itself immediately after `mm::init`): PMM and the Direct Physical
//! Map are live, the boot CPU is the only thread, and PIC/timer IRQs
//! are not yet armed — nothing concurrent can allocate or observe the
//! drained window. Sitting after telemetry init is deliberate: the
//! mid-op refusal ladder drives the real `create_new_vspace`, whose
//! telemetry mapping arm only runs when `TELEMETRY_PHYS_FRAME` is
//! nonzero. Everything the probe holds is freed
=======
//! Runs once from `main.rs` immediately after `mm::init`: PMM and the
//! Direct Physical Map are live, the boot CPU is the only thread, and
//! PIC/timer IRQs are not yet armed — nothing concurrent can allocate
//! or observe the drained window. Everything the probe holds is freed
>>>>>>> ff944847a (merge(lane03): sync to integration fc3b4b3 + argv handoff for run <name> <args>)
//! before it returns, so the rest of boot (cap/sched/syscall init, the
//! init spawn at ring 3) is the post-exhaustion liveness proof the gate
//! asserts downstream.
//!
//! ## Drain shape
//!
//! `PMM::allocate(0)` — the order-0 path every `FrameAllocator` client
//! takes — until it refuses. The allocated-frame ledger lives IN the
//! drained frames themselves: each frame's first 8 bytes (written via
//! the direct map) hold the previously allocated frame's address, so
//! the probe needs no heap and no memory-size-dependent table. Frees
//! run chain-head-first (reverse of allocation); the host bench in
//! `kernel/tests/r01a-host/src/phase2_tests/pmm_frame_exhaustion.rs`
//! (`lifo_free_scaling_diagnostic`) shows that order coalesces cleanly —
//! 8192-frame free-all measured at ~0.2 ms native, and the observed
//! ~25k-frame drain of the 256 MiB gate profile completed well inside
//! the QEMU timeout.
//!
//! ## Marker chain (ordered; `verdict=FAIL` is a global reject marker)
//!
//! ```text
<<<<<<< HEAD
//! [LANE09] frame-exhaustion: begin baseline=<F0> largest-order=<L0>
//! [LANE09] frame-exhaustion: alloc-until-refusal count=<N> residual=<R>
//! [LANE09] frame-exhaustion: refusal=clean re-refused=yes consistent-drained=yes
//! [LANE09] frame-exhaustion: frag drained largest-order=-1 free=0
//! [LANE09] frame-exhaustion: alive post-refusal
//! [LANE09] frame-exhaustion: mid-op-refusal refused=3/3 restored=yes
//! [LANE09] frame-exhaustion: mid-op-recovery create-ok=yes restored=yes
//! [LANE09] frame-exhaustion: freed=<K> realloc-ok=<K>
//! [LANE09] frame-exhaustion: recovered baseline=<F0> free=<F1> largest-order=<L1> consistent=yes
//! [LANE09] frame-exhaustion: verdict=PASS
//! ```
//!
//! The mid-op rungs prove the layer ABOVE the allocator's own boundary:
//! a `PMM::allocate` `None` landing mid-flight inside a multi-frame
//! kernel operation. `create_new_vspace` (the `SYS_VSPACE_CREATE`
//! primitive — ring-3 reachable, and the kernel manifest spawn's
//! address-space step) needs PML4 + PDPT + PD + PT = 4 frames for its
//! telemetry arm; rungs K = 1..3 must each refuse with the pool back at
//! K (pre-fix that arm was an `expect()` — the ladder would have taken
//! the whole boot down). The K = 4 control must succeed and
//! `destroy_vspace` must hand all 4 frames back.
=======
//! [LANE09] frame-exhaustion: begin baseline=<F0>
//! [LANE09] frame-exhaustion: alloc-until-refusal count=<N> residual=<R>
//! [LANE09] frame-exhaustion: refusal=clean re-refused=yes consistent-drained=yes
//! [LANE09] frame-exhaustion: alive post-refusal
//! [LANE09] frame-exhaustion: freed=<K> realloc-ok=<K>
//! [LANE09] frame-exhaustion: recovered baseline=<F0> free=<F1> consistent=yes
//! [LANE09] frame-exhaustion: verdict=PASS
//! ```
>>>>>>> ff944847a (merge(lane03): sync to integration fc3b4b3 + argv handoff for run <name> <args>)

use super::address::{DIRECT_MAP_OFFSET, PhysAddr};
use super::pmm::PMM;

/// Bounded free/realloc subset (task step 2). 16 frames is small enough
/// to be a strict subset on any reachable gate size yet large enough to
/// exercise repeated free+alloc cycles.
const SUBSET: usize = 16;

/// Write/read the chain link in a drained frame's first 8 bytes via the
/// Direct Physical Map. Only called on frames the probe holds (they are
/// allocated, so no free-list metadata lives there), and every RAM frame
/// is inside the direct-map window by the time `mm::init` returns.
#[inline]
unsafe fn link_write(frame: u64, next: u64) {
    unsafe {
        *((frame + DIRECT_MAP_OFFSET) as *mut u64) = next;
    }
}

#[inline]
unsafe fn link_read(frame: u64) -> u64 {
    unsafe { *((frame + DIRECT_MAP_OFFSET) as *const u64) }
}

/// Run the exhaustion boundary proof once. Never panics: every
/// expectation is funnelled into the `verdict` print — a `FAIL` verdict
/// (or a missing marker) is how the gate reads structural failure.
pub fn run() {
    let mut problems: u32 = 0;

    // ── Phase 1: drain order-0 through the real alloc path ────────────
    let mut head: u64 = 0;
    let mut drained: u64 = 0;
    let baseline;
<<<<<<< HEAD
    let baseline_largest;
    {
        let mut pmm = PMM.lock();
        baseline = pmm.free_frames();
        // LANE-09 order>0 observability: record the largest satisfiable
        // order now so the drained/recovered markers can show the
        // transition. -1 == fully drained pool (the [MM] frag shape).
        baseline_largest = pmm.largest_free_order().map_or(-1i64, |o| o as i64);
        crate::serial_println!(
            "[LANE09] frame-exhaustion: begin baseline={} largest-order={}",
            baseline,
            baseline_largest
        );
=======
    {
        let mut pmm = PMM.lock();
        baseline = pmm.free_frames();
        crate::serial_println!("[LANE09] frame-exhaustion: begin baseline={}", baseline);
>>>>>>> ff944847a (merge(lane03): sync to integration fc3b4b3 + argv handoff for run <name> <args>)
        loop {
            match pmm.allocate(0) {
                Some(addr) => {
                    let a = addr.as_u64();
                    unsafe { link_write(a, head) };
                    head = a;
                    drained += 1;
                }
                None => break,
            }
        }
        let residual = pmm.free_frames();
        crate::serial_println!(
            "[LANE09] frame-exhaustion: alloc-until-refusal count={} residual={}",
            drained,
            residual
        );
        // (a) reaching this line at all is the clean-refusal proof — a
        // panic/wedge in the drain would stop the marker chain.
        // (b) bookkeeping while fully drained: the intrusive free-list
        // walk must see zero free frames and consistent lists, and a
        // still-drained retry must refuse again (bounded refusal).
        let consistent = residual == 0 && pmm.verify_reservations(&[]).is_ok();
        let re_refused = pmm.allocate(0).is_none();
        if drained != baseline as u64 || residual != 0 {
            problems += 1;
        }
        if !consistent {
            problems += 1;
        }
        if !re_refused {
            problems += 1;
        }
        crate::serial_println!(
            "[LANE09] frame-exhaustion: refusal=clean re-refused={} consistent-drained={}",
            if re_refused { "yes" } else { "no" },
            if consistent { "yes" } else { "no" }
        );
<<<<<<< HEAD
        // Order>0 fragmentation surface at the boundary: with zero free
        // frames the largest satisfiable order must collapse to -1.
        let drained_largest = pmm.largest_free_order().map_or(-1i64, |o| o as i64);
        crate::serial_println!(
            "[LANE09] frame-exhaustion: frag drained largest-order={} free={}",
            drained_largest,
            pmm.free_frames()
        );
        if drained_largest != -1 {
            problems += 1;
        }
=======
>>>>>>> ff944847a (merge(lane03): sync to integration fc3b4b3 + argv handoff for run <name> <args>)
        // (c) alive under total exhaustion: serial + PMM lock cycle work
        // with zero free frames held.
        crate::serial_println!("[LANE09] frame-exhaustion: alive post-refusal");
    }

<<<<<<< HEAD
    // ── Phase 1.5: mid-op refusal ladder — the propagation boundary ──
    // Phase 1 proved the allocator's own boundary; this rung-ladder
    // proves the boundary one layer up: a PMM `None` mid-allocation
    // INSIDE a multi-frame kernel operation must refuse the operation
    // and hand back every frame its partial run took — never panic.
    //
    // The operation exercised is the REAL `create_new_vspace` (ring-3
    // reachable via SYS_VSPACE_CREATE; also the kernel manifest spawn
    // path). Its telemetry arm used to `.expect()` on the page-table
    // walk — a kernel panic at exactly this boundary. The telemetry VA
    // lives in the fresh PML4's empty user half, so a create needs
    // PML4 + PDPT + PD + PT = 4 frames. With K free frames, K ∈ {1,2,3}
    // must return `None` and the fix's in-create teardown must return
    // the PMM to exactly K free frames; K = 4 must succeed and a
    // `destroy_vspace` on the result must return all 4. Placement after
    // `init_telemetry_page` (main.rs) is what arms the telemetry arm.
    {
        // Lock discipline: PMM is held for each free/count step ONLY —
        // create_new_vspace and destroy_vspace take PMM (and CAP_SPACE)
        // internally, so holding the lock across them self-deadlocks.
        let mut refused: u64 = 0;
        let mut restored = true;
        for k in 1..=3usize {
            // Free ONE more frame off the chain head — cumulative pool
            // depth entering this rung is exactly k.
            {
                let mut pmm = PMM.lock();
                let next = unsafe { link_read(head) };
                if pmm.free(PhysAddr::new(head), 0).is_err() {
                    restored = false;
                }
                head = next;
            }
            match super::vmm::create_new_vspace(None) {
                Some(root) => {
                    // A create that succeeds below the 4-frame need
                    // means the telemetry arm was skipped — flag it,
                    // then still tear down so the accounting check
                    // stays honest.
                    restored = false;
                    let _ = super::vmm::destroy_vspace(root);
                }
                None => refused += 1,
            }
            if PMM.lock().free_frames() != k {
                restored = false;
            }
        }
        crate::serial_println!(
            "[LANE09] frame-exhaustion: mid-op-refusal refused={}/3 restored={}",
            refused,
            if restored { "yes" } else { "no" }
        );
        if refused != 3 || !restored {
            problems += 1;
        }

        // Positive control at K = 4: the same operation must succeed
        // when the PMM can pay, and destroying the result must hand
        // every frame back (PML4 + 3 tables; the shared telemetry leaf
        // is skipped by the destroy walk).
        {
            let mut pmm = PMM.lock();
            let next = unsafe { link_read(head) };
            if pmm.free(PhysAddr::new(head), 0).is_err() {
                problems += 1;
            }
            head = next;
        }
        let mut recovery_ok = false;
        if let Some(root) = super::vmm::create_new_vspace(None) {
            if super::vmm::destroy_vspace(root).is_ok() && PMM.lock().free_frames() == 4 {
                recovery_ok = true;
            }
        }
        let final_depth = PMM.lock().free_frames();
        crate::serial_println!(
            "[LANE09] frame-exhaustion: mid-op-recovery create-ok={} restored={}",
            if recovery_ok { "yes" } else { "no" },
            if final_depth == 4 { "yes" } else { "no" }
        );
        if !recovery_ok {
            problems += 1;
        }

        // Re-drain the 4 rung frames back into the held chain so the
        // remaining phases see the same fully-drained state.
        {
            let mut pmm = PMM.lock();
            for _ in 0..4 {
                match pmm.allocate(0) {
                    Some(addr) => {
                        let a = addr.as_u64();
                        unsafe { link_write(a, head) };
                        head = a;
                    }
                    None => {
                        problems += 1;
                        break;
                    }
                }
            }
            if pmm.free_frames() != 0 {
                problems += 1;
            }
        }
    }

=======
>>>>>>> ff944847a (merge(lane03): sync to integration fc3b4b3 + argv handoff for run <name> <args>)
    // ── Phase 2: bounded free + realloc — the recovery window ─────────
    {
        let mut pmm = PMM.lock();
        let mut freed: u64 = 0;
        let mut kept_next: u64 = head;
        for _ in 0..SUBSET {
            if kept_next == 0 {
                break;
            }
            let next = unsafe { link_read(kept_next) };
            if pmm.free(PhysAddr::new(kept_next), 0).is_err() {
                problems += 1;
            }
            kept_next = next;
            freed += 1;
        }
        head = kept_next;
        let after_subset_free = pmm.free_frames();
        let mut realloc_ok: u64 = 0;
        for _ in 0..freed {
            match pmm.allocate(0) {
                Some(addr) => {
                    let a = addr.as_u64();
                    unsafe { link_write(a, head) };
                    head = a;
                    realloc_ok += 1;
                }
                None => break,
            }
        }
        // Net accounting must return to the drained boundary: freeing K
        // frames then allocating K frames is the alloc-after-free proof.
        if after_subset_free as u64 != freed || realloc_ok != freed {
            problems += 1;
        }
        if pmm.free_frames() != 0 {
            problems += 1;
        }
        crate::serial_println!(
            "[LANE09] frame-exhaustion: freed={} realloc-ok={}",
            freed,
            realloc_ok
        );
    }

    // ── Phase 3: free all — full accounting recovery ──────────────────
    {
        let mut pmm = PMM.lock();
        let mut returned: u64 = 0;
        while head != 0 {
            let next = unsafe { link_read(head) };
            if pmm.free(PhysAddr::new(head), 0).is_err() {
                problems += 1;
            }
            head = next;
            returned += 1;
        }
        let free_after = pmm.free_frames();
<<<<<<< HEAD
        // Full free-all on the drained pool must coalesce back to AT
        // LEAST the baseline largest order. It can legitimately exceed
        // it: coalescing may merge buddy pairs ACROSS adjacent UEFI
        // regions that init decomposed separately. The accounting check
        // (free_after == baseline) stays exact; the order check is a
        // lower bound only.
        let recovered_largest = pmm.largest_free_order().map_or(-1i64, |o| o as i64);
        let consistent = pmm.verify_reservations(&[]).is_ok()
            && free_after == baseline
            && returned == drained
            && recovered_largest >= baseline_largest;
=======
        let consistent = pmm.verify_reservations(&[]).is_ok()
            && free_after == baseline
            && returned == drained;
>>>>>>> ff944847a (merge(lane03): sync to integration fc3b4b3 + argv handoff for run <name> <args>)
        if !consistent {
            problems += 1;
        }
        crate::serial_println!(
<<<<<<< HEAD
            "[LANE09] frame-exhaustion: recovered baseline={} free={} largest-order={} consistent={}",
            baseline,
            free_after,
            recovered_largest,
=======
            "[LANE09] frame-exhaustion: recovered baseline={} free={} consistent={}",
            baseline,
            free_after,
>>>>>>> ff944847a (merge(lane03): sync to integration fc3b4b3 + argv handoff for run <name> <args>)
            if consistent { "yes" } else { "no" }
        );
    }

    if problems == 0 && drained > 0 {
        crate::serial_println!("[LANE09] frame-exhaustion: verdict=PASS");
    } else {
        // `verdict=FAIL` sits in $RejectMarkers — the gate fails closed.
        crate::serial_println!(
            "[LANE09] frame-exhaustion: verdict=FAIL problems={} drained={}",
            problems,
            drained
        );
    }
}
