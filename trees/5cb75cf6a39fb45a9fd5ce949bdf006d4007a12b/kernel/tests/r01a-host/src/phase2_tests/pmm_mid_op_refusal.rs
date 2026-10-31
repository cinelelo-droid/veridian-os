//! LANE-09 — mid-operation PMM-`None` propagation-boundary host tests.
//!
//! Follow-up to `pmm_frame_exhaustion.rs`: that suite proved the PMM's
//! OWN boundary (`allocate` returns `None` on drain, bookkeeping stays
//! consistent). This one proves the boundary ONE LAYER UP — a `None`
//! landing mid-flight inside a multi-frame kernel operation must refuse
//! the operation, not panic the kernel, and must hand back every frame
//! its partial run took.
//!
//! The production fix this covers: `create_new_vspace`'s telemetry arm
//! (`kernel/src/mm/vmm.rs`) used to `.expect()` on the page-table walk —
//! a kernel panic reachable from ring 3 via `SYS_VSPACE_CREATE` (and via
//! `spawn_component`) whenever the PMM could pay for the PML4 but not
//! for the PDPT/PD/PT the fresh user-half telemetry map needs. The arm
//! now runs the same unregistered-root `destroy_vspace` teardown the
//! `SYS_VSPACE_CREATE` handler uses on a registry-full refusal, then
//! returns `None` → `u64::MAX`. `kernel/src/loader/elf.rs`'s three
//! load-loop `expect()`s got the same conversion to the function's
//! existing `Option` contract.
//!
//! What is modelled vs pinned — `kernel/src/mm/vmm.rs` cannot run on
//! host (page-table derefs go through the direct map; `active_pml4`
//! reads CR3), so, exactly as `mm_map_anon_atomic.rs` does for the
//! syscall loop, the tests drive a MIRROR of the operation's frame
//! footprint against the REAL `BuddyAllocator` (`mm_s7a::pmm`,
//! production source via `#[path]`, identity mode) and pin the
//! production wiring by source so the mirror cannot drift:
//!
//!   * `model_vspace_create` mirrors `create_new_vspace`'s order-0
//!     footprint (PML4 + PDPT + PD + PT = 4 frames — the telemetry VA
//!     sits in the fresh PML4's empty user half) and the fix's refusal
//!     contract: a `None` at depth `d` frees the `d`-frame prefix and
//!     the operation refuses. The assertions that make that meaningful
//!     — pool depth restored to K at every rung, `verify_reservations`
//!     consistent, a realloc probe succeeding on the returned frames,
//!     and a second full drain reaching the same ceiling — run against
//!     the real allocator.
//!   * `*_pinned_by_source` tests read `vmm.rs`/`elf.rs`/`syscall/mod.rs`
//!     and assert the propagation wiring itself (mutation criterion:
//!     reintroduce the `expect`, drop the teardown, or drop the
//!     unmapped-frame free and these tests fail while the model still
//!     passes).
//!
//! Software-model evidence only — no hardware claim; the live boundary
//! proof is the QEMU probe's mid-op refusal ladder
//! (`lane09-frame-exhaustion-probe`, gate profile
//! `lane09-frame-exhaust`).

use crate::mm_s7a::address::PhysAddr;
use crate::mm_s7a::pmm::BuddyAllocator;
use veridian_shared::boot_info::{MemoryMap, MemoryRegion, MemoryRegionKind};

const PAGE: u64 = 4096;

/// The create_new_vspace order-0 frame footprint exercised by the
/// telemetry arm: PML4 for the address space, then PDPT + PD + PT for
/// the telemetry page's fresh user-half table chain.
const VSPACE_CREATE_NEED: usize = 4;

fn aligned_span(pages: u64) -> (*mut u8, u64) {
    unsafe {
        let layout =
            std::alloc::Layout::from_size_align((pages * PAGE) as usize, PAGE as usize).unwrap();
        let ptr = std::alloc::alloc(layout);
        assert!(!ptr.is_null());
        (ptr, ptr as u64)
    }
}

fn free_span(ptr: *mut u8, pages: u64) {
    unsafe {
        std::alloc::dealloc(
            ptr,
            std::alloc::Layout::from_size_align((pages * PAGE) as usize, PAGE as usize).unwrap(),
        )
    }
}

fn usable_map(base: u64, pages: u64) -> MemoryMap {
    let mut map = MemoryMap::empty();
    map.add_region(MemoryRegion {
        start: base,
        size: pages * PAGE,
        kind: MemoryRegionKind::Usable,
    });
    map
}

/// Drain every frame via the real `allocate(0)` path; frames are kept
/// in a Vec (no ledger-in-frames needed — the model holds them for the
/// operation, not for a boot-time probe).
fn drain_all(pmm: &mut BuddyAllocator) -> Vec<u64> {
    let mut held = Vec::new();
    while let Some(addr) = pmm.allocate(0) {
        held.push(addr.as_u64());
    }
    held
}

/// Mirror of `create_new_vspace`'s footprint and the fix's refusal
/// contract: needs `VSPACE_CREATE_NEED` frames; a `None` at depth `d`
/// frees the `d`-frame prefix (what the in-create `destroy_vspace` does
/// to the partially-linked table tree) and the operation refuses.
/// Success returns the held frames so the caller can tear them down —
/// mirroring `destroy_vspace` on an unregistered root, which frees
/// every table plus the PML4 but never the shared telemetry leaf (a
/// leaf this model does not allocate — the telemetry frame is a
/// pre-existing global).
fn model_vspace_create(pmm: &mut BuddyAllocator) -> Option<Vec<u64>> {
    let mut held: Vec<u64> = Vec::with_capacity(VSPACE_CREATE_NEED);
    for _ in 0..VSPACE_CREATE_NEED {
        match pmm.allocate(0) {
            Some(a) => held.push(a.as_u64()),
            None => {
                for f in held.drain(..) {
                    pmm.free(PhysAddr::new(f), 0)
                        .expect("free of a live mid-op frame must succeed");
                }
                return None;
            }
        }
    }
    Some(held)
}

/// (boundary) At every rung K ∈ {0..3} of the refusal ladder — pool
/// depth K, operation needs 4 — the operation must refuse (`None`-arm
/// typed refusal in production) AND the PMM must be back at exactly K
/// free frames: no partial-table/PML4 leak. A realloc probe on the
/// returned frames and a `verify_reservations` walk prove the
/// allocator is still consistent, not merely numerically restored.
#[test]
fn mid_op_refusal_ladder_restores_pool_at_each_rung() {
    let (ptr, base) = aligned_span(64);
    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&usable_map(base, 64), &[]);
    let baseline = pmm.free_frames();
    assert!(baseline > VSPACE_CREATE_NEED, "span must yield frames");

    let mut held = drain_all(&mut pmm);
    assert_eq!(pmm.free_frames(), 0, "drain must reach the boundary");

    // Rungs 0..=3: cumulative pool depth k; every rung must refuse with
    // the pool restored to k. Rung 0 is the pre-existing clean-refusal
    // case (operation refuses before taking anything).
    for k in 0..VSPACE_CREATE_NEED {
        if k > 0 {
            let f = held.pop().expect("chain holds drained frames");
            pmm.free(PhysAddr::new(f), 0).expect("rung free");
            assert_eq!(pmm.free_frames(), k, "pool depth entering rung");
        }
        assert!(
            model_vspace_create(&mut pmm).is_none(),
            "rung {k}: create must refuse below the 4-frame need"
        );
        assert_eq!(
            pmm.free_frames(),
            k,
            "rung {k}: refusal must hand the whole prefix back"
        );
        // Realloc probe at rung k: at k = 0 the pool is still fully
        // drained — a retry must refuse again (the bounded-refusal
        // contract); at k > 0 the returned frames must be really
        // reusable, not just re-counted.
        if k == 0 {
            assert!(
                pmm.allocate(0).is_none(),
                "rung 0: still-drained retry must refuse"
            );
        } else {
            let probe = pmm.allocate(0).expect("rung probe alloc must succeed");
            pmm.free(probe, 0).expect("rung probe free");
            assert_eq!(pmm.free_frames(), k, "rung {k}: probe must not leak");
        }
    }
    pmm.verify_reservations(&[])
        .expect("free lists inconsistent after the refusal ladder");

    // Control rung K = 4: success path — the same operation must go
    // through when the PMM can pay, and tearing the result down must
    // return every frame (mirrors `destroy_vspace`: PML4 + 3 tables).
    let f = held.pop().expect("chain holds drained frames");
    pmm.free(PhysAddr::new(f), 0).expect("control free");
    assert_eq!(pmm.free_frames(), VSPACE_CREATE_NEED);
    let tables = model_vspace_create(&mut pmm).expect("control: create must succeed at K=4");
    assert_eq!(
        pmm.free_frames(),
        0,
        "control: create consumes the footprint"
    );
    for f in tables {
        pmm.free(PhysAddr::new(f), 0)
            .expect("control teardown free");
    }
    assert_eq!(
        pmm.free_frames(),
        VSPACE_CREATE_NEED,
        "control: teardown must return the full footprint"
    );

    // Post-boundary consistency: re-drain reaches the same ceiling and
    // free-all restores the baseline — the ladder left no poisoned
    // accounting.
    let mut held2 = drain_all(&mut pmm);
    held.append(&mut held2);
    assert_eq!(
        held.len(),
        baseline,
        "second drain reaches the same ceiling"
    );
    for f in held {
        pmm.free(PhysAddr::new(f), 0).expect("final free");
    }
    assert_eq!(pmm.free_frames(), baseline, "baseline restored");
    pmm.verify_reservations(&[])
        .expect("free lists inconsistent after recovery");
    free_span(ptr, 64);
}

/// (boundary, deep) A larger pool exercises the ladder where multiple
/// successful ops interleave with refusals: two live creates consume 8
/// frames; a third at depth < 4 must refuse and leave BOTH live
/// creates' frames untouched — the refusal must not reclaim frames it
/// does not own.
#[test]
fn mid_op_refusal_does_not_touch_live_footprints() {
    let (ptr, base) = aligned_span(64);
    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&usable_map(base, 64), &[]);
    let baseline = pmm.free_frames();

    let first = model_vspace_create(&mut pmm).expect("first create");
    let second = model_vspace_create(&mut pmm).expect("second create");
    let depth_with_two_live = baseline - 2 * VSPACE_CREATE_NEED;
    assert_eq!(pmm.free_frames(), depth_with_two_live);

    // Drain the rest, then free 3 — a third create sees depth 3 and
    // must refuse while the two live footprints stay allocated.
    let mut held = drain_all(&mut pmm);
    for _ in 0..3 {
        let f = held.pop().expect("drained frames");
        pmm.free(PhysAddr::new(f), 0).expect("depth free");
    }
    assert_eq!(pmm.free_frames(), 3);
    assert!(model_vspace_create(&mut pmm).is_none());
    assert_eq!(
        pmm.free_frames(),
        3,
        "refused create restores its own prefix"
    );
    for f in &first {
        // Live frames must still be owned: freeing them now must be the
        // FIRST free the allocator sees for each (a leaked double-free
        // or premature reclaim would surface as an Err here).
        pmm.free(PhysAddr::new(*f), 0)
            .expect("live footprint intact");
    }
    for f in &second {
        pmm.free(PhysAddr::new(*f), 0)
            .expect("live footprint intact");
    }
    for f in held {
        pmm.free(PhysAddr::new(f), 0).expect("final free");
    }
    assert_eq!(pmm.free_frames(), baseline);
    pmm.verify_reservations(&[])
        .expect("free lists consistent after live-footprint refusal");
    free_span(ptr, 64);
}

/// Source gate for the `create_new_vspace` fix — the propagation wiring
/// itself, so the mirrors above cannot drift:
///
///   * the telemetry arm (`telemetry_phys != 0`) contains NO `.expect(`
///     — the pre-fix panic;
///   * the arm refuses through `destroy_vspace` + `return None` —
///     partial-tree teardown, then the function's `Option` contract;
///   * `destroy_vspace`'s reclaim still frees the user-half tables AND
///     the PML4 itself (the frames the arm relies on getting back).
///
/// Mutation criterion: reinstate the `expect`, drop the teardown, or
/// skip the PML4 free and this test fails while the model still passes.
#[test]
fn vspace_create_telemetry_arm_pinned_by_source() {
    let vmm_src =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../src/mm/vmm.rs"))
            .expect("read mm/vmm.rs")
            .replace("\r\n", "\n");

    let fn_start = vmm_src
        .find("pub fn create_new_vspace")
        .expect("create_new_vspace present");
    let fn_end = vmm_src[fn_start..]
        .find("\npub fn active_pml4")
        .map(|i| fn_start + i)
        .expect("next fn boundary");
    let body = &vmm_src[fn_start..fn_end];
    assert!(
        body.contains("-> Option<PhysAddr>") || body.contains("Option<PhysAddr>"),
        "create_new_vspace must keep its Option contract"
    );

    let arm_start = body
        .find("telemetry_phys != 0")
        .expect("telemetry arm present");
    let arm = &body[arm_start..];
    assert!(
        !arm.contains(".expect("),
        "telemetry arm must not panic under PMM pressure — found .expect("
    );
    let teardown = arm
        .find("destroy_vspace(new_pml4_phys)")
        .expect("telemetry arm must tear down the partial VSpace");
    let refused = arm
        .find("return None")
        .expect("telemetry arm must refuse via None");
    assert!(
        teardown < refused,
        "teardown must precede the refusal (destroy, then return None)"
    );

    // The reclaim the arm relies on: destroy_vspace_reclaim frees the
    // user-half tables AND the PML4 itself.
    let reclaim_start = vmm_src
        .find("fn destroy_vspace_reclaim")
        .expect("reclaim body present");
    let reclaim = &vmm_src[reclaim_start..];
    assert!(
        reclaim.contains("pmm.lock().free(root, 0)"),
        "reclaim must free the PML4 frame itself"
    );
    assert!(
        reclaim.contains("TELEMETRY_USER_VA"),
        "reclaim must keep skipping the shared telemetry leaf"
    );

    // And the syscall boundary stays typed: SYS_VSPACE_CREATE maps the
    // None arm to u64::MAX, never an unwrap.
    let mod_src = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/syscall/mod.rs"
    ))
    .expect("read syscall/mod.rs")
    .replace("\r\n", "\n");
    let arm_start = mod_src
        .find("SYS_VSPACE_CREATE =>")
        .expect("SYS_VSPACE_CREATE arm");
    let arm_end = mod_src[arm_start..]
        .find("SYS_VSPACE_MAP_FRAME =>")
        .map(|i| arm_start + i)
        .expect("next arm boundary");
    let arm = &mod_src[arm_start..arm_end];
    let create = arm.find("create_new_vspace(color)").expect("create call");
    let none_arm = arm[create..]
        .find("None =>")
        .map(|i| create + i)
        .expect("None arm present");
    assert!(
        arm[none_arm..].contains("u64::MAX"),
        "SYS_VSPACE_CREATE must map create failure to u64::MAX"
    );
}

/// Source gate for the `load_elf` fix: the PT_LOAD page loop must carry
/// no `expect()` on allocation or mapping — each failure path returns
/// `None` (the function's existing contract; `spawn_component::fail()`
/// then tears the doomed VSpace down), and the map-failure arm frees
/// the never-linked frame before refusing (the SYS_VSPACE_MAP_ANON
/// rule: an unmapped frame has no PTE for the teardown walk to find).
///
/// Mutation criterion: reinstate any of the three `expect`s, or drop
/// the free before the map-failure `return None`, and this test fails.
#[test]
fn elf_loader_oom_arms_pinned_by_source() {
    let elf_src = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/loader/elf.rs"
    ))
    .expect("read loader/elf.rs")
    .replace("\r\n", "\n");

    assert!(
        elf_src.contains("-> Option<u64>"),
        "load_elf must keep its Option contract"
    );
    for gone in [
        ".expect(\"Failed to allocate physical frame for ELF segment\")",
        ".expect(\"Failed to map ELF segment page\")",
        ".expect(\"Failed to remap ELF segment page\")",
    ] {
        assert!(
            !elf_src.contains(gone),
            "load-loop panic path reinstated: {gone}"
        );
    }

    // The alloc-failure arm refuses via None.
    let alloc_arm = elf_src
        .find("PMM exhausted mid-segment")
        .expect("alloc-refusal marker present");
    assert!(
        elf_src[alloc_arm..].contains("return None"),
        "alloc failure must refuse via None"
    );

    // The map-failure arm frees the never-linked frame BEFORE refusing —
    // order matters: without the free the frame leaks out of the doomed
    // VSpace's reach.
    let map_arm = elf_src
        .find("segment map: page table OOM")
        .expect("map-refusal marker present");
    let free_pos = elf_src[map_arm..]
        .find("free(frame, 0)")
        .expect("map failure must free the unmapped frame");
    let ret_pos = elf_src[map_arm..]
        .find("return None")
        .expect("map failure must refuse via None");
    assert!(
        free_pos < ret_pos,
        "the unmapped frame must be freed BEFORE the refusal"
    );

    // The remap arm (already-mapped page) refuses without touching the
    // live mapping.
    let remap_arm = elf_src
        .find("segment remap: page table OOM")
        .expect("remap-refusal marker present");
    assert!(
        elf_src[remap_arm..].contains("return None"),
        "remap failure must refuse via None"
    );
}
