//! Lane 13 (`sec-remediation`) — VSpace lifecycle hygiene, task-2 wave.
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

use crate::cap::capability::{CapRights, CapType, Capability};
use crate::cap::space::{CAP_SPACE, CapabilitySpace};
use crate::cap::cdt::CDT;
use crate::mm::address::PhysAddr;
use crate::mm::pmm::PMM;
use crate::mm::vmm;
use crate::sched::scheduler::{self, ThreadEntry, TestTcb, THREADS};
use crate::sched::tcb::ThreadState;

static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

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

/// Full hygiene reset: registry, translations, threads, pending exits.
fn reset_all() {
    vmm::reset_vspaces();
    scheduler::reset_pending_exits();
    for i in 0..scheduler::MAX_THREADS {
        *THREADS[i].lock() = None;
    }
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
    let owner = 42u64;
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
        vmm::register_vspace(over, 43),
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

/// owner == 0 is the unattributed kernel/test class — unreachable from
/// userland — and exempt, so bootstrap bookkeeping cannot wedge itself.
/// The same exemption fills the registry to prove the global-full
/// refusal still stands at 128.
#[test]
fn vspace_quota_exempts_owner_zero_and_full_registry_refuses() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset_all();
    for i in 0..128u64 {
        let root = PhysAddr::new(0x2000_0000 + i * 0x1000);
        assert!(
            vmm::register_vspace(root, 0),
            "unattributed record {i} must not hit the per-owner quota"
        );
    }
    assert!(
        !vmm::register_vspace(PhysAddr::new(0x2FFF_F000), 0),
        "registry full at 128 must refuse regardless of owner"
    );
    assert!(
        !vmm::register_vspace(PhysAddr::new(0x2FFF_E000), 77),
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
    assert!(vmm::register_vspace(vspace, root));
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
    assert!(vmm::register_vspace(vspace, root));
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
    assert!(vmm::register_vspace(vspace, root));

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
    assert!(vmm::register_vspace(vspace, root));

    assert!(scheduler::record_pending_exit(5, vspace));
    crate::cap::space::destroy_cspace_handle(root_cap.object_handle())
        .expect("destroy owner cspace");
    assert!(
        vmm::vspace_is_registered(vspace),
        "pending-exit VSpace must be left to reap_exited_thread"
    );

    scheduler::release_pending_exit(5);
    assert_eq!(vmm::sweep_dead_owner_vspaces(), 1);
    assert!(!vmm::vspace_is_registered(vspace));
}

/// Unattributed kernel records (owner 0) are never sweep candidates.
#[test]
fn orphan_sweep_skips_unattributed_records() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset_all();
    let _ = fresh_global_space();
    let vspace = PhysAddr::new(0x0400_4000);
    assert!(vmm::register_vspace(vspace, 0));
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
    assert!(vmm::register_vspace(vspace, root));

    // Kill the owner via the inner `CapabilitySpace::destroy_cspace`
    // method — the orphan sweep lives in the free-function wrappers, so
    // this leaves a genuine owner-dead record for the drain to reclaim.
    {
        let mut space = CAP_SPACE.lock();
        space.destroy_cspace(root).expect("free root cnode");
    }
    let _ = root_cap; // cap is now stale; the sweep only needs the dead id.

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
            scheduler::record_pending_exit(4 + i, PhysAddr::new(0x5000_0000 + i as u64)),
            "pending-exit record {i} must fit"
        );
    }
    assert!(
        !scheduler::record_pending_exit(12, PhysAddr::new(0x5000_8000)),
        "the 9th pending exit must refuse, leaving the process intact"
    );
    scheduler::release_pending_exit(4);
    assert!(
        scheduler::record_pending_exit(12, PhysAddr::new(0x5000_8000)),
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
    assert!(vmm::register_vspace(vspace, root));

    // Owner mismatch refuses; the record is untouched.
    {
        let mut space = CAP_SPACE.lock();
        assert!(
            !vmm::destroy_vspace_if_orphan(vspace, root + 999, &mut space),
            "a stale snapshot naming a recycled root must refuse"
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
    {
        let mut space = CAP_SPACE.lock();
        assert!(!vmm::destroy_vspace_if_orphan(vspace, root, &mut space));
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
    {
        let mut space = CAP_SPACE.lock();
        assert!(vmm::destroy_vspace_if_orphan(vspace, root, &mut space));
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
    assert!(vmm::register_vspace(vspace, root));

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
