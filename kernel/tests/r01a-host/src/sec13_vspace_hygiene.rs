//! Lane 13 (`sec-remediation`) — VSpace lifecycle hygiene, task-2 + r2 waves.
//!
//! R2 adds the registry owner-death audit results: the `walk_pins`
//! live-table observer claim (`pin_vspace_walk`/`unpin_vspace_walk` —
//! the destroy-claim idea applied to the `unmap_frame_translations`
//! live-record check and every other foreign-VSpace walk) and the
//! `BOUND_INTERRUPTS` owner-death sweep (`sweep_dead_irq_bindings` at
//! the reclaim drain points + `unbind_irq_if_dead` fast prune in
//! `trigger_hardware_interrupt`).
//!
//! Covers the four handoff items:
//!
//! * T1 — orphaned registered-VSpace reclamation: a record in
//!   `CREATED_VSPACES` whose *owning* CSpace is dead used to pin the slot,
//!   the page tables, and every non-cap-owned leaf forever. The mirror
//!   exercises the production drain points: `cap::space::destroy_cspace`
//!   / `destroy_cspace_handle` and `drain_pending_reclaim` all tail-call
//!   `vmm::sweep_dead_owner_vspaces` — which resolves to the harness
//!   mirror of the same shape (collect under CREATED_VSPACES → per-
//!   candidate liveness/thread checks unlocked → destroy_vspace).
//! * T2 — interrupt-cap decode on the IOAPIC path: verified already
//!   covered by lane-15's merged gates (irq_in_range on BIND/ACK before
//!   register arithmetic, mint-time sub-range containment); a thin pin
//!   here records the adjudication so a regression names this lane.
//! * T3 — per-owner quota on `register_vspace`: fail-closed before slot
//!   allocation; owner 0 (unattributed kernel/test records) is exempt.
//! * T4 — pending-exit capacity: the `try_lock` drop in
//!   `update_vspace_affinity` silently orphaned the affinity bit, making
//!   `destroy_vspace` refuse forever — pending-exit slots pinned, frames
//!   leaked. Pinned to the blocking lock; capacity contract exercised on
//!   the mirror.
//!
//! GLOBAL STATE: tests share the production CAP_SPACE, the mirror
//! CREATED_VSPACES/TRANSLATIONS, the mirror THREADS and PENDING_EXIT
//! table — all tests serialise on TEST_LOCK and reset shared state.

use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle, OWNER_ROOT_NONE};
use crate::cap::space::{CAP_SPACE, CapabilitySpace};
use crate::cap::cdt::CDT;
use crate::mm::address::PhysAddr;
use crate::mm::pmm::PMM;
use crate::mm::vmm;
use crate::sched::scheduler::{self, ThreadEntry, TestTcb, THREADS};
use crate::sched::tcb::ThreadState;

use crate::test_sync::SHARED_STATE as TEST_LOCK;

// ─── Fixtures ────────────────────────────────────────────────────────────

fn setup_usable_ram() {
    unsafe {
        crate::BOOT_INFO = None;
    }
    let info = Box::new(crate::BootInfo {
        memory_map: crate::MemoryMap::empty(),
        framebuffer: None,
    });
    let info: &'static mut crate::BootInfo = Box::leak(info);
    info.memory_map.add_region(crate::MemoryRegion {
        start: 0xA0_0000,
        size: 0x20_0000,
        kind: crate::boot_info::MemoryRegionKind::Usable,
    });
    unsafe {
        crate::BOOT_INFO = Some(info);
    }
}

/// Reset the *global* CAP_SPACE and install a minimal root CNode
/// (radix 6 + self-cap at slot 0), like the sec15 fixture. Returns the
/// root cnode id and the live root capability.
fn fresh_global_space() -> (u64, Capability) {
    setup_usable_ram();
    CDT.lock().init(2048);
    PMM.lock().reset();
    let mut space = CAP_SPACE.lock();
    const EMPTY: CapabilitySpace = CapabilitySpace::new();
    *space = EMPTY;
    let root = space.test_create_cnode(6).expect("root CNode");
    space
        .test_insert_cap(
            root,
            0,
            Capability::new(CapType::CNode, CapRights::ALL, root),
        )
        .expect("root self cap");
    let root_cap = space.test_slot_cap(root, 0).expect("root cap");
    drop(space);
    (root, root_cap)
}

/// Full hygiene reset: registry, translations, threads, pending exits,
/// IRQ bindings, and the masked-line log.
fn reset_all() {
    vmm::reset_vspaces();
    scheduler::reset_pending_exits();
    for i in 0..scheduler::MAX_THREADS {
        *THREADS[i].lock() = None;
    }
    *crate::syscall::abi::BOUND_INTERRUPTS.lock() = [const { None }; 16];
    crate::arch::x86_64::ioapic::reset_masked_lines();
    CapabilitySpace::test_force_draining(false);
    CapabilitySpace::test_clear_pending_reclaim();
    CapabilitySpace::test_set_orphan_work_pending(false);
}

fn install_thread_on_vspace(idx: usize, vspace: PhysAddr, state: ThreadState) {
    *THREADS[idx].lock() = Some(ThreadEntry {
        tcb: TestTcb {
            vspace_root: vspace,
            state,
            ..TestTcb::new()
        },
    });
}

/// L13-6: resolve the live generation-exact owner stamp for a fixture
/// root — mirrors the production `cspace_root_stamp` resolution the
/// attribution sites perform inside their CAP_SPACE hold.
fn live_root_handle(root: u64) -> ObjectHandle {
    CAP_SPACE
        .lock()
        .test_handle_for(CapType::CNode, root)
        .expect("live root handle")
}

// ─── T3: per-owner VSpace quota ─────────────────────────────────────────

/// One owning CSpace may hold at most MAX_VSPACES_PER_OWNER live records;
/// the refusal happens BEFORE slot allocation so a breached create rolls
/// back cleanly (the SYS_VSPACE_CREATE arm destroys the fresh VSpace).
/// Mutation criterion: drop the quota check — the (limit + 1)-th
/// registration succeeds and the test fails.
#[test]
fn vspace_quota_bounds_one_owner() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset_all();
    // L13-6: quota keys off the generation-exact stamp — a synthetic
    // handle models an owner instance.
    let owner = ObjectHandle {
        id: 42,
        generation: 1,
    };
    for i in 0..vmm::MAX_VSPACES_PER_OWNER {
        let root = PhysAddr::new(0x1000_0000 + (i as u64) * 0x1000);
        assert!(
            vmm::register_vspace(root, owner),
            "registration {i} within quota must succeed"
        );
    }
    let over = PhysAddr::new(0x1000_0000 + 0xFF000);
    assert!(
        !vmm::register_vspace(over, owner),
        "quota + 1 registrations must refuse"
    );
    // A different owner is unaffected.
    assert!(
        vmm::register_vspace(
            over,
            ObjectHandle {
                id: 43,
                generation: 1
            }
        ),
        "quota is per-owner, not global"
    );
    // Releasing a record frees quota room.
    {
        let mut space = CAP_SPACE.lock();
        vmm::destroy_vspace(PhysAddr::new(0x1000_0000), &mut space);
    }
    assert!(
        vmm::register_vspace(PhysAddr::new(0x1000_1000_0000), owner),
        "a released slot must be re-usable under quota"
    );
}

/// `OWNER_ROOT_NONE` is the unattributed kernel/test class — unreachable
/// from userland — and exempt, so bootstrap bookkeeping cannot wedge itself.
/// The same exemption fills the registry to prove the global-full
/// refusal still stands at 128.
#[test]
fn vspace_quota_exempts_owner_zero_and_full_registry_refuses() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset_all();
    for i in 0..128u64 {
        let root = PhysAddr::new(0x2000_0000 + i * 0x1000);
        assert!(
            vmm::register_vspace(root, OWNER_ROOT_NONE),
            "unattributed record {i} must not hit the per-owner quota"
        );
    }
    assert!(
        !vmm::register_vspace(PhysAddr::new(0x2FFF_F000), OWNER_ROOT_NONE),
        "registry full at 128 must refuse regardless of owner"
    );
    assert!(
        !vmm::register_vspace(
            PhysAddr::new(0x2FFF_E000),
            ObjectHandle {
                id: 77,
                generation: 1
            }
        ),
        "a live owner cannot register into a full registry either"
    );
}

// ─── T1: dead-owner orphan sweep ────────────────────────────────────────

/// End-to-end: a registered VSpace whose owning CSpace is destroyed
/// through the production `destroy_cspace_handle` wrapper is reclaimed
/// by the sweep wired into that wrapper's tail — record released, leaf
/// frames returned to the PMM.
/// Mutation criterion: drop the sweep call — the record survives and the
/// leaf frame never appears in the free log.
#[test]
fn orphan_sweep_reclaims_vspace_when_owner_cspace_dies() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset_all();
    let (root, root_cap) = fresh_global_space();

    let vspace = PhysAddr::new(0x0400_0000);
    let leaf_va = crate::mm::address::VirtAddr::new(0x0040_0000);
    let leaf_phys = PhysAddr::new(0x00A0_0000);
    assert!(vmm::register_vspace(vspace, live_root_handle(root)));
    vmm::PageTableManager::new_for_process(vspace).map_page(leaf_va, leaf_phys);
    let _ = PMM.lock().take_free_log();

    // The owner dies — the supervisor kill path (TCB_DELETE leaves the
    // CSpace; a later destroy reaps everything it owned).
    crate::cap::space::destroy_cspace_handle(root_cap.object_handle())
        .expect("destroy owner cspace");

    assert!(
        !vmm::vspace_is_registered(vspace),
        "dead-owner VSpace record must be reclaimed by the sweep"
    );
    let log = PMM.lock().take_free_log();
    assert!(
        log.iter().any(|(phys, order, _)| *phys == leaf_phys && *order == 0),
        "orphan leaf frame must reach the PMM free log: {log:?}"
    );
}

/// A live owner is never a sweep candidate.
#[test]
fn orphan_sweep_keeps_live_owner() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset_all();
    let (root, _cap) = fresh_global_space();
    let vspace = PhysAddr::new(0x0400_1000);
    assert!(vmm::register_vspace(vspace, live_root_handle(root)));
    assert_eq!(vmm::sweep_dead_owner_vspaces(), 0);
    assert!(vmm::vspace_is_registered(vspace));
}

/// The record owner is the *registrar's* CSpace — init creates the
/// agents' VSpaces. A dead registrar with a still-referenced VSpace
/// (blocked tenant, cross-CSpace user) must keep the record: sweeping
/// under a live tenant would be UAF.
#[test]
fn orphan_sweep_keeps_thread_referenced_vspace() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset_all();
    let (root, root_cap) = fresh_global_space();
    let vspace = PhysAddr::new(0x0400_2000);
    assert!(vmm::register_vspace(vspace, live_root_handle(root)));

    // A live (merely blocked) tenant still names this VSpace.
    install_thread_on_vspace(5, vspace, ThreadState::BlockedOnReceive);
    crate::cap::space::destroy_cspace_handle(root_cap.object_handle())
        .expect("destroy owner cspace");
    assert!(
        vmm::vspace_is_registered(vspace),
        "dead-owner but thread-referenced VSpace must survive the sweep"
    );

    // Once the last tenant is gone the next sweep reclaims it.
    *THREADS[5].lock() = None;
    assert_eq!(vmm::sweep_dead_owner_vspaces(), 1);
    assert!(!vmm::vspace_is_registered(vspace));
}

/// A pending-exit record legitimately outlives its owner CSpace — the
/// A3 reaper owns that destroy; the sweep must not race it. (Belt and
/// suspenders: a pending-exit thread also references the VSpace, but the
/// pending gate is the explicit ownership boundary.)
#[test]
fn orphan_sweep_defers_to_pending_exit_reaper() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset_all();
    let (root, root_cap) = fresh_global_space();
    let vspace = PhysAddr::new(0x0400_3000);
    assert!(vmm::register_vspace(vspace, live_root_handle(root)));

    assert!(scheduler::record_pending_exit(5, 5, vspace, None));
    crate::cap::space::destroy_cspace_handle(root_cap.object_handle())
        .expect("destroy owner cspace");
    assert!(
        vmm::vspace_is_registered(vspace),
        "pending-exit VSpace must be left to reap_exited_thread"
    );

    scheduler::release_pending_exit(5, 5);
    assert_eq!(vmm::sweep_dead_owner_vspaces(), 1);
    assert!(!vmm::vspace_is_registered(vspace));
}

/// Unattributed kernel records (`OWNER_ROOT_NONE`) are never sweep
/// candidates.
#[test]
fn orphan_sweep_skips_unattributed_records() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset_all();
    let _ = fresh_global_space();
    let vspace = PhysAddr::new(0x0400_4000);
    assert!(vmm::register_vspace(vspace, OWNER_ROOT_NONE));
    assert_eq!(vmm::sweep_dead_owner_vspaces(), 0);
    assert!(vmm::vspace_is_registered(vspace));
}

/// The periodic drain point (`drain_pending_reclaim`) also runs the
/// sweep — a refused first-pass destroy is retried on later drains.
#[test]
fn drain_pending_reclaim_runs_orphan_sweep() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset_all();
    let (root, root_cap) = fresh_global_space();
    let vspace = PhysAddr::new(0x0400_5000);
    assert!(vmm::register_vspace(vspace, live_root_handle(root)));

    // Kill the owner via the inner `CapabilitySpace::destroy_cspace`
    // method — the orphan sweep lives in the free-function wrappers, so
    // this leaves a genuine owner-dead record for the drain to reclaim.
    {
        let mut space = CAP_SPACE.lock();
        space.destroy_cspace(root).expect("free root cnode");
    }
    let _ = root_cap; // cap is now stale; the sweep only needs the dead handle.

    let _ = crate::cap::space::drain_pending_reclaim();
    assert!(
        !vmm::vspace_is_registered(vspace),
        "drain_pending_reclaim tail must sweep dead-owner VSpaces"
    );
}

// ─── T4: pending-exit capacity ──────────────────────────────────────────

/// The 8-slot pending-exit table is bounded and fail-closed: the ninth
/// concurrent exit is refused with the process fully intact, and a
/// released/reaped slot is reusable. Sentinels: `slot.0 == 0` means
/// empty — safe only because alloc_slot never hands out the idle
/// indices 0-3 (pinned in source below).
#[test]
fn pending_exit_capacity_is_bounded_and_reusable() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset_all();
    for i in 0..8usize {
        assert!(
            scheduler::record_pending_exit(4 + i, (4 + i) as u64, PhysAddr::new(0x5000_0000 + i as u64), None),
            "pending-exit record {i} must fit"
        );
    }
    assert!(
        !scheduler::record_pending_exit(12, 12, PhysAddr::new(0x5000_8000), None),
        "the 9th pending exit must refuse, leaving the process intact"
    );
    scheduler::release_pending_exit(4, 4);
    assert!(
        scheduler::record_pending_exit(12, 12, PhysAddr::new(0x5000_8000), None),
        "a reaped/released slot must be reusable"
    );
}

// ─── Source gates (wiring + ordering pins) ──────────────────────────────

fn kernel_src(rel: &str) -> String {
    std::fs::read_to_string(format!("{}/../../src/{}", env!("CARGO_MANIFEST_DIR"), rel))
        .unwrap_or_else(|e| panic!("read {rel}: {e}"))
}

fn arm_body<'a>(src: &'a str, arm: &str) -> &'a str {
    let at = src.find(arm).unwrap_or_else(|| panic!("arm {arm}"));
    let rest = &src[at..];
    let end = rest
        .find("\n        }")
        .map(|i| at + i)
        .unwrap_or_else(|| panic!("arm {arm} end"));
    &src[at..end]
}

fn fn_body<'a>(src: &'a str, name: &str) -> &'a str {
    let at = src.find(name).unwrap_or_else(|| panic!("fn {name}"));
    let rest = &src[at..];
    let end = rest
        .find("\n}")
        .map(|i| at + i)
        .unwrap_or_else(|| panic!("fn {name} end"));
    &src[at..end]
}

/// T4 fix pin: the affinity update must not be droppable — a missed
/// update pins `destroy_vspace` eligibility forever.
#[test]
fn gate_affinity_update_cannot_be_dropped() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("mm/vmm.rs");
    let body = fn_body(&src, "fn update_vspace_affinity");
    assert!(
        body.contains("CREATED_VSPACES.lock()"),
        "update_vspace_affinity must take the blocking lock"
    );
    assert!(
        !body.contains("try_lock"),
        "a droppable affinity update permanently poisons destroy eligibility"
    );
}

/// T1 wiring pins: both CSpace-destroy entries and the periodic drain
/// must tail-call the orphan sweep; the sweep itself must apply the
/// owner-dead + thread-referenced + pending-exit guards.
#[test]
fn gate_orphan_sweep_drain_points() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("cap/space.rs");
    for f in ["pub fn destroy_cspace(", "pub fn destroy_cspace_handle"] {
        let body = fn_body(&src, f);
        assert!(
            body.contains("sweep_dead_owner_vspaces()"),
            "{f} must run the dead-owner VSpace sweep after release"
        );
    }
    let drain = fn_body(&src, "pub(crate) fn drain_pending_reclaim");
    assert!(
        drain.contains("sweep_dead_owner_vspaces()"),
        "drain_pending_reclaim must retry the orphan sweep"
    );

    let vmm_src = kernel_src("mm/vmm.rs");
    let sweep = fn_body(&vmm_src, "pub fn sweep_dead_owner_vspaces");
    for guard in ["pending_exit_names", "cspace_root_live", "vspace_referenced"] {
        assert!(
            sweep.contains(guard),
            "sweep must consult {guard} before destroy_vspace_orphan"
        );
    }
    let destroy = sweep
        .find("destroy_vspace_orphan(root, owner)")
        .expect("sweep destroys via the owner-verified claim");
    let liveness = sweep.find("cspace_root_live").unwrap();
    assert!(
        liveness < destroy,
        "the dead-owner check must precede destroy_vspace_orphan"
    );
    assert!(
        sweep.contains("entry.destroying"),
        "sweep must skip records already claimed by another destroyer"
    );
}

/// T1 claim-protocol pins: the orphan destroy must be atomic with the
/// record-present/owner checks, and the reaper must use the
/// record-scoped variant so a sweep-completed destroy reads as done,
/// never a second walk of a freed PML4.
#[test]
fn gate_destroy_claim_is_atomic_and_reaper_scoped() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let vmm_src = kernel_src("mm/vmm.rs");
    let claim = fn_body(&vmm_src, "fn claim_vspace_destroy");
    for check in [
        "affinity.load() != 0",
        "owner_cspace_root != owner",
        "entry.destroying",
        "require_record && !saw_record",
    ] {
        assert!(claim.contains(check), "claim must verify {check}");
    }
    for entry in [
        "fn destroy_vspace_orphan",
        "fn destroy_vspace_registered",
        "fn unclaim_vspace_destroy",
    ] {
        assert!(vmm_src.contains(entry), "vmm.rs must define {entry}");
    }

    let sched_src = kernel_src("sched/scheduler.rs");
    let reaper = fn_body(&sched_src, "fn reap_exited_thread");
    assert!(
        reaper.contains("destroy_vspace_registered"),
        "reaper must use the record-scoped destroy — a released record means the VSpace is gone"
    );
    assert!(
        reaper.contains("VSpace destroy already in progress"),
        "reaper must retry while a concurrent destroyer holds the claim"
    );
}

/// T1 claim semantics on the mirror: the orphan destroy refuses a wrong
/// owner and a claimed record; the correct owner claims and destroys.
#[test]
fn orphan_claim_checks_owner_and_blocks_second_destroyer() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset_all();
    let (root, _cap) = fresh_global_space();
    let vspace = PhysAddr::new(0x0400_6000);
    assert!(vmm::register_vspace(vspace, live_root_handle(root)));

    // Owner mismatch refuses; the record is untouched.
    {
        let mut space = CAP_SPACE.lock();
        assert!(
            !vmm::destroy_vspace_if_orphan(
                vspace,
                ObjectHandle {
                    id: root + 999,
                    generation: 1
                },
                &mut space
            ),
            "a stale snapshot naming a recycled owner must refuse"
        );
    }
    assert!(vmm::vspace_is_registered(vspace));

    // An in-flight claim refuses every other destroyer.
    {
        let mut registry = vmm::CREATED_VSPACES.lock();
        let entry = registry
            .iter_mut()
            .flatten()
            .find(|e| e.root == vspace)
            .expect("record present");
        entry.destroying = true;
    }
    // Resolve outside the CAP_SPACE hold — the helper takes the lock.
    let owner_handle = live_root_handle(root);
    {
        let mut space = CAP_SPACE.lock();
        assert!(!vmm::destroy_vspace_if_orphan(
            vspace,
            owner_handle,
            &mut space
        ));
        vmm::destroy_vspace(vspace, &mut space); // plain destroy refused too
    }
    assert!(
        vmm::vspace_is_registered(vspace),
        "a claimed record must survive a second destroyer"
    );

    // Unclaim; the owner-matched orphan destroy completes.
    {
        let mut registry = vmm::CREATED_VSPACES.lock();
        let entry = registry
            .iter_mut()
            .flatten()
            .find(|e| e.root == vspace)
            .expect("record present");
        entry.destroying = false;
    }
    let owner_handle = live_root_handle(root);
    {
        let mut space = CAP_SPACE.lock();
        assert!(vmm::destroy_vspace_if_orphan(
            vspace,
            owner_handle,
            &mut space
        ));
    }
    assert!(!vmm::vspace_is_registered(vspace));
}

/// The sweep leaves a claimed (mid-destroy) orphan for its destroyer —
/// reclaim stays serialized even when the owner is dead.
#[test]
fn orphan_sweep_skips_claimed_record() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset_all();
    let (root, _cap) = fresh_global_space();
    let vspace = PhysAddr::new(0x0400_7000);
    assert!(vmm::register_vspace(vspace, live_root_handle(root)));

    // Kill the owner CNode directly (no sweep tail), then mark the
    // record claimed as a mid-walk destroyer would leave it.
    {
        let mut space = CAP_SPACE.lock();
        space.destroy_cspace(root).expect("free root cnode");
    }
    {
        let mut registry = vmm::CREATED_VSPACES.lock();
        let entry = registry
            .iter_mut()
            .flatten()
            .find(|e| e.root == vspace)
            .expect("record present");
        entry.destroying = true;
    }

    assert_eq!(
        vmm::sweep_dead_owner_vspaces(),
        0,
        "a claimed orphan must not be double-destroyed"
    );
    assert!(vmm::vspace_is_registered(vspace));

    // The claim clearing (destroy finished or refused) re-enables it.
    {
        let mut registry = vmm::CREATED_VSPACES.lock();
        let entry = registry
            .iter_mut()
            .flatten()
            .find(|e| e.root == vspace)
            .expect("record present");
        entry.destroying = false;
    }
    assert_eq!(vmm::sweep_dead_owner_vspaces(), 1);
    assert!(!vmm::vspace_is_registered(vspace));
}

/// T3 wiring pin: the per-owner quota lives inside `register_vspace`
/// before slot allocation.
#[test]
fn gate_register_vspace_has_owner_quota() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("mm/vmm.rs");
    let body = fn_body(&src, "pub fn register_vspace");
    assert!(
        body.contains("MAX_VSPACES_PER_OWNER"),
        "register_vspace must enforce the per-owner quota"
    );
    let quota = body.find(">= MAX_VSPACES_PER_OWNER").unwrap();
    let refused = body.find("Outcome::QuotaRefused").unwrap();
    let slot_scan = body.find("for slot in registry.iter_mut()").unwrap();
    assert!(
        quota < refused && refused < slot_scan,
        "quota refusal must precede slot allocation"
    );
    // The registry hold must stay a pure leaf: no serial prints inside
    // the lock — the blocking update_vspace_affinity (T4) relies on every
    // CREATED_VSPACES section never acquiring another lock.
    let outcome_decl = body.find("let outcome = {").unwrap();
    let outcome_close = body.find("match outcome").unwrap();
    assert!(
        !body[outcome_decl..outcome_close].contains("serial_println"),
        "no serial_println inside the CREATED_VSPACES hold"
    );
}

/// T4 sentinel pin: the pending-exit table uses `slot.0 == 0` as empty;
/// safe only while `alloc_slot` skips the idle indices 0-3.
#[test]
fn gate_pending_exit_sentinel_zero_is_unallocatable() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("sched/scheduler.rs");
    let body = fn_body(&src, "pub fn alloc_slot");
    assert!(
        body.contains("for i in 4..MAX_THREADS"),
        "alloc_slot must keep indices 0-3 out of reach of SYS_PROCESS_EXIT"
    );
}

/// T2 adjudication pin: lane-15 already gates the interrupt decode —
/// this records that L13 verified the coverage rather than duplicating
/// it. The Interrupt cap is looked up typed+READ before its object_ref
/// low bits are trusted, and the IOAPIC range check precedes register
/// arithmetic on both paths.
#[test]
fn gate_irq_cap_decode_is_typed_and_bounded() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("syscall/mod.rs");
    for arm in ["SYS_INTERRUPT_BIND =>", "SYS_IRQ_ACK =>"] {
        let body = arm_body(&src, arm);
        let typed = body
            .find("CapType::Interrupt, CapRights::READ")
            .unwrap_or_else(|| panic!("{arm}: Interrupt cap lookup must be typed+READ"));
        let bound = body
            .find("irq_in_range(irq)")
            .unwrap_or_else(|| panic!("{arm}: irq must be bounded"));
        assert!(typed < bound, "{arm}: cap decode precedes range check");
    }
}

// ─── R2: live-table walk pins (L13-2) ─────────────────────────────────

/// R2-A primary: a held walk pin must refuse every destroy claim so the
/// walker's page tables cannot be freed mid-read — the check-then-walk
/// TOCTOU that let `unmap_frame_translations` walk a PML4 a concurrent
/// `sweep_dead_owner_vspaces` had just freed. The pin is check-and-claim
/// under ONE CREATED_VSPACES hold.
/// Mutation criterion: drop the `walk_pins != 0` gate in
/// `claim_vspace_destroy` — the destroy proceeds under the pin and the
/// record-survival assert fails.
#[test]
fn walk_pin_blocks_destroy_until_released() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset_all();
    let (root, _cap) = fresh_global_space();
    let vspace = PhysAddr::new(0x0500_0000);
    let leaf_va = crate::mm::address::VirtAddr::new(0x0040_0000);
    let leaf_phys = PhysAddr::new(0x00B0_0000);
    assert!(vmm::register_vspace(vspace, live_root_handle(root)));
    vmm::PageTableManager::new_for_process(vspace).map_page(leaf_va, leaf_phys);

    assert!(
        vmm::pin_vspace_walk(vspace),
        "a live unclaimed record must pin"
    );
    {
        let mut space = CAP_SPACE.lock();
        vmm::destroy_vspace(vspace, &mut space);
    }
    assert!(
        vmm::vspace_is_registered(vspace),
        "destroy must refuse while a walk pin is held"
    );
    assert_eq!(
        vmm::PageTableManager::new_for_process(vspace).translate(leaf_va),
        Some(leaf_phys),
        "a refused destroy must leave the walker's tables live"
    );

    vmm::unpin_vspace_walk(vspace);
    {
        let mut space = CAP_SPACE.lock();
        vmm::destroy_vspace(vspace, &mut space);
    }
    assert!(
        !vmm::vspace_is_registered(vspace),
        "the released pin must let the retrying destroy converge"
    );
}

/// A refused pin is the fail-closed verdict: missing record (dead or
/// never tracked — the C2-N1 unprovable class), mid-teardown, or
/// saturated. Unpin on a missing record is a documented no-op.
#[test]
fn walk_pin_refuses_missing_destroying_and_saturated() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset_all();
    let (root, _cap) = fresh_global_space();

    // Missing record — dead/never-registered roots refuse.
    assert!(!vmm::pin_vspace_walk(PhysAddr::new(0xDEAD_0000)));

    let vspace = PhysAddr::new(0x0500_1000);
    assert!(vmm::register_vspace(vspace, live_root_handle(root)));

    // Mid-teardown: a claimed destroy owns the tables — no new walkers.
    {
        let mut registry = vmm::CREATED_VSPACES.lock();
        for entry in registry.iter_mut().flatten() {
            if entry.root == vspace {
                entry.destroying = true;
            }
        }
    }
    assert!(
        !vmm::pin_vspace_walk(vspace),
        "a destroying record must refuse a new walk pin"
    );
    {
        let mut registry = vmm::CREATED_VSPACES.lock();
        for entry in registry.iter_mut().flatten() {
            if entry.root == vspace {
                entry.destroying = false;
            }
        }
    }

    // Saturation: MAX_VSPACE_WALK_PINS concurrent walkers, then refuse.
    for _ in 0..vmm::MAX_VSPACE_WALK_PINS {
        assert!(vmm::pin_vspace_walk(vspace));
    }
    assert!(
        !vmm::pin_vspace_walk(vspace),
        "pin saturation must fail closed"
    );
    for _ in 0..vmm::MAX_VSPACE_WALK_PINS {
        vmm::unpin_vspace_walk(vspace);
    }
    assert!(vmm::pin_vspace_walk(vspace), "released pins must free room");
    vmm::unpin_vspace_walk(vspace);

    // Unpin on a missing record is a no-op, never a panic/underflow.
    vmm::unpin_vspace_walk(PhysAddr::new(0xDEAD_0000));
}

/// The owner-death sweep defers to a held pin the same way the explicit
/// destroy does ("VSpace teardown observer active" is the transient
/// retry class — never a sweep failure).
#[test]
fn walk_pin_defers_orphan_sweep() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset_all();
    let (root, _root_cap) = fresh_global_space();
    let vspace = PhysAddr::new(0x0500_2000);
    assert!(vmm::register_vspace(vspace, live_root_handle(root)));

    // The walker pins while the record is live; then the owner dies via
    // the INNER destroy (no drain tail) so the record is orphaned under
    // the held pin.
    assert!(vmm::pin_vspace_walk(vspace));
    {
        let mut space = CAP_SPACE.lock();
        space.destroy_cspace(root).expect("destroy owner cspace");
    }

    assert_eq!(
        vmm::sweep_dead_owner_vspaces(),
        0,
        "a pinned record defers the sweep — destroy retries later"
    );
    assert!(vmm::vspace_is_registered(vspace));

    vmm::unpin_vspace_walk(vspace);
    assert_eq!(
        vmm::sweep_dead_owner_vspaces(),
        1,
        "after the pin releases the next sweep converges"
    );
    assert!(!vmm::vspace_is_registered(vspace));
}

/// R2-B primary (flagged item): `unmap_frame_translations`' live-record
/// check is now a held walk pin — a frame mapped into a VSpace that is
/// mid-teardown (claim held by the destroyer) must be RETAINED, its
/// mapping record left for the destroyer's own `drop_dead_vspace_records`
/// sweep. Before the pin the bare `vspace_is_registered` verdict went
/// stale the instant the registry lock dropped.
/// Mutation criterion: restore the unlocked liveness read or drop the
/// pin-refusal retain — the frame frees under a reclaiming VSpace.
#[test]
fn revoke_retains_frame_while_target_vspace_tearing_down() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset_all();
    let (root, _root_cap) = fresh_global_space();

    // Frame carved from an untyped, mapped into a registered VSpace.
    let frame_phys;
    let frame_id;
    {
        let mut space = CAP_SPACE.lock();
        let ut = crate::cap::untyped::UntypedMemory::new_owned(
            PhysAddr::new(0xA0_0000),
            20,
            5,
        );
        let ut_handle = space.alloc_untyped(ut).expect("alloc untyped");
        space
            .test_insert_cap(
                root,
                1,
                Capability::for_object(CapType::Untyped, CapRights::ALL, ut_handle),
            )
            .expect("untyped cap");
        let frame_cap = space
            .retype_into_slot(
                root,
                ut_handle.id,
                CapRights::ALL,
                2,
                CapType::Frame,
                12,
                1,
            )
            .expect("retype frame");
        frame_id = frame_cap.object_ref;
        frame_phys = space.frame_object(frame_id).expect("frame").phys_base();
    }

    let vspace = PhysAddr::new(0x0500_3000);
    let va = crate::mm::address::VirtAddr::new(0x0040_0000);
    assert!(vmm::register_vspace(vspace, live_root_handle(root)));
    vmm::PageTableManager::new_for_process(vspace).map_page(va, frame_phys);
    let mapper_handle = live_root_handle(root);
    {
        let mut space = CAP_SPACE.lock();
        space
            .frame_object_mut(frame_id)
            .expect("frame mut")
            .add_mapping(vspace, va.as_u64(), 0x1, mapper_handle);
    }

    // The owner begins teardown: claim held → every walk pin refuses.
    {
        let mut registry = vmm::CREATED_VSPACES.lock();
        for entry in registry.iter_mut().flatten() {
            if entry.root == vspace {
                entry.destroying = true;
            }
        }
    }

    {
        let mut space = CAP_SPACE.lock();
        space.revoke_cap_in_slot(root, 2).expect("revoke frame cap");
        assert!(
            space.frame_object(frame_id).is_some(),
            "a frame mapped into a mid-teardown VSpace must be retained"
        );
    }

    // The destroyer finishes: its own sweep retires the mapping record
    // (release the claim the test held open) and the deferred free
    // converges through the drain.
    {
        let mut registry = vmm::CREATED_VSPACES.lock();
        for entry in registry.iter_mut().flatten() {
            if entry.root == vspace {
                entry.destroying = false;
            }
        }
    }
    {
        let mut space = CAP_SPACE.lock();
        vmm::destroy_vspace(vspace, &mut space);
        let _ = space.orphan_sweep(usize::MAX);
        assert!(
            space.frame_object(frame_id).is_none(),
            "after teardown the retained frame must converge to free"
        );
    }
}

// ─── R2: BOUND_INTERRUPTS owner-death sweep (L13-2) ───────────────────

/// Fixture: a second CSpace owning a notification; returns
/// (owner_root_id, owner_root_cap, notification_cap). Killing the owner
/// via the INNER `CapabilitySpace::destroy_cspace` (no drain tail) leaves
/// the binding orphaned until the next sweep — the mechanical leak this
/// wave closes.
fn bound_dead_notification() -> (u64, Capability, Capability) {
    let (owner_root, owner_cap) = {
        let mut space = CAP_SPACE.lock();
        let owner = space.test_create_cnode(6).expect("owner cnode");
        space
            .test_insert_cap(
                owner,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, owner),
            )
            .expect("owner self cap");
        let owner_cap = space.test_slot_cap(owner, 0).expect("owner cap");
        (owner, owner_cap)
    };
    let notif_cap = {
        let mut space = CAP_SPACE.lock();
        space
            .test_create_notification(owner_root, 1)
            .expect("notification");
        space.test_slot_cap(owner_root, 1).expect("notification cap")
    };
    (owner_root, owner_cap, notif_cap)
}

/// Dead-notification bindings are swept and their IOAPIC line masked —
/// before this wave the slot leaked forever AND an unmasked abandoned
/// line stormed doomed revalidations on every trigger.
/// Mutation criterion: drop `sweep_dead_irq_bindings` — the slot survives
/// and MASKED_LINES stays empty.
#[test]
fn irq_binding_sweep_drops_dead_binding_and_masks_line() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset_all();
    let (_root, _cap) = fresh_global_space();
    let (owner_root, _owner_cap, notif_cap) = bound_dead_notification();

    {
        let mut table = crate::syscall::abi::BOUND_INTERRUPTS.lock();
        table[0] = Some(crate::syscall::abi::BoundInterrupt {
            irq: 7,
            notification: notif_cap.clone(),
            badge: 0xAB,
            delivery: crate::syscall::abi::IrqDelivery::IoApic,
        });
    }

    // Owner dies WITHOUT a drain tail — inner destroy only.
    {
        let mut space = CAP_SPACE.lock();
        space.destroy_cspace(owner_root).expect("destroy owner");
    }
    assert!(
        !crate::cap::space::cap_still_live(&notif_cap),
        "the notification cap must be dead after owner destroy"
    );

    let freed = crate::syscall::abi::sweep_dead_irq_bindings();
    assert_eq!(freed, 1, "exactly the dead binding is reclaimed");
    assert!(
        crate::syscall::abi::BOUND_INTERRUPTS
            .lock()
            .iter()
            .all(|slot| slot.is_none()),
        "the dead binding's slot must be freed"
    );
    assert_eq!(
        crate::arch::x86_64::ioapic::MASKED_LINES.lock().as_slice(),
        &[7u8],
        "the IOAPIC line must be masked as the slot drops"
    );

    // Idempotent: a second sweep finds nothing.
    assert_eq!(crate::syscall::abi::sweep_dead_irq_bindings(), 0);
}

/// A live notification's binding survives the sweep untouched.
#[test]
fn irq_binding_sweep_keeps_live_binding() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset_all();
    let (_root, _cap) = fresh_global_space();
    let (_owner_root, _owner_cap, notif_cap) = bound_dead_notification();

    crate::syscall::abi::BOUND_INTERRUPTS.lock()[2] =
        Some(crate::syscall::abi::BoundInterrupt {
            irq: 11,
            notification: notif_cap,
            badge: 0xCD,
            delivery: crate::syscall::abi::IrqDelivery::IoApic,
        });
    assert_eq!(crate::syscall::abi::sweep_dead_irq_bindings(), 0);
    assert!(
        crate::syscall::abi::BOUND_INTERRUPTS.lock()[2].is_some(),
        "a live binding must survive the sweep"
    );
    assert!(
        crate::arch::x86_64::ioapic::MASKED_LINES.lock().is_empty(),
        "a live binding's line must NOT be masked"
    );
}

/// `unbind_irq_if_dead` is identity-exact: it prunes only the slot whose
/// irq AND generation-exact notification handle match — a recycled
/// binding on the same IRQ is never collateral.
#[test]
fn unbind_irq_if_dead_is_identity_exact() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset_all();
    let (_root, _cap) = fresh_global_space();
    let (owner_root, _owner_cap, dead_notif_cap) = bound_dead_notification();
    let live_notif_cap = {
        let mut space = CAP_SPACE.lock();
        let live_owner = space.test_create_cnode(6).expect("live owner cnode");
        space
            .test_insert_cap(
                live_owner,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, live_owner),
            )
            .expect("live owner self cap");
        space
            .test_create_notification(live_owner, 1)
            .expect("live notification");
        space.test_slot_cap(live_owner, 1).expect("live notification cap")
    };

    {
        let mut table = crate::syscall::abi::BOUND_INTERRUPTS.lock();
        table[0] = Some(crate::syscall::abi::BoundInterrupt {
            irq: 9,
            notification: dead_notif_cap.clone(),
            badge: 1,
            delivery: crate::syscall::abi::IrqDelivery::IoApic,
        });
        table[1] = Some(crate::syscall::abi::BoundInterrupt {
            irq: 9,
            notification: live_notif_cap.clone(),
            badge: 2,
            delivery: crate::syscall::abi::IrqDelivery::IoApic,
        });
    }
    {
        let mut space = CAP_SPACE.lock();
        space.destroy_cspace(owner_root).expect("destroy dead owner");
    }

    assert!(
        crate::syscall::abi::unbind_irq_if_dead(9, &dead_notif_cap),
        "the dead binding must prune"
    );
    {
        let table = crate::syscall::abi::BOUND_INTERRUPTS.lock();
        assert!(table[0].is_none(), "the dead slot is freed");
        let Some(live) = &table[1] else {
            panic!("the live binding at the same IRQ must survive");
        };
        assert_eq!(live.badge, 2);
    }

    // A live notification refuses prune even when the caller asks.
    assert!(
        !crate::syscall::abi::unbind_irq_if_dead(9, &live_notif_cap),
        "a live notification's binding is never pruned"
    );
}

/// Drain-point integration: `destroy_cspace_handle`'s tail now sweeps
/// dead IRQ bindings — the owner-death reclaim reaches the IRQ table
/// through the same drain the VSpace sweep already rode.
/// Mutation criterion: drop the sweep call from the destroy tails — the
/// binding survives the owner's destroy.
#[test]
fn destroy_cspace_tail_sweeps_dead_irq_bindings() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset_all();
    let (_root, _cap) = fresh_global_space();
    let (_owner_root, owner_cap, notif_cap) = bound_dead_notification();

    crate::syscall::abi::BOUND_INTERRUPTS.lock()[3] =
        Some(crate::syscall::abi::BoundInterrupt {
            irq: 13,
            notification: notif_cap,
            badge: 0xEE,
            delivery: crate::syscall::abi::IrqDelivery::IoApic,
        });

    crate::cap::space::destroy_cspace_handle(owner_cap.object_handle())
        .expect("destroy owner cspace via drain wrapper");

    assert!(
        crate::syscall::abi::BOUND_INTERRUPTS
            .lock()
            .iter()
            .all(|slot| slot.is_none()),
        "the destroy tail's sweep must free the orphaned binding"
    );
    assert_eq!(
        crate::arch::x86_64::ioapic::MASKED_LINES.lock().as_slice(),
        &[13u8],
        "the drain sweep masks the line as it prunes"
    );
}

/// Source gate: `unmap_frame_translations` resolves the liveness check
/// through `pin_vspace_walk` — never a bare unlocked `vspace_is_registered`
/// read — and releases the pin on every exit from the walk.
#[test]
fn gate_unmap_frame_translations_holds_walk_pin() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let src = kernel_src("cap/space.rs");
    let body = fn_body(&src, "fn unmap_frame_translations");
    assert!(
        body.contains("pin_vspace_walk"),
        "the live-record check must be a held walk pin"
    );
    assert!(
        body.contains("unpin_vspace_walk"),
        "every walk exit must release the pin"
    );
    let pin = body.find("pin_vspace_walk").unwrap();
    let unpin = body.find("unpin_vspace_walk").unwrap();
    assert!(pin < unpin, "the claim precedes the release");
    assert!(
        !body.contains("vspace_is_registered"),
        "a bare liveness read inside the walk re-opens the check-then-walk TOCTOU"
    );
}
