//! # Capability Space Manager
//!
//! Owns CNodes and capability-addressable kernel objects used by syscalls.
//!
//! Uses static pre-allocated arrays to achieve zero-dynamic-allocation.

use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use crate::irqmutex::IrqMutex as Mutex;

use crate::ipc::endpoint::IpcEndpoint;
use crate::ipc::notification::Notification;
use crate::mm::address::PhysAddr;

use super::capability::{
    CDT_NODE_NONE, CapRights, CapType, Capability, GEN_NONE, OWNER_ROOT_NONE, ObjectHandle,
    TableId, created_cap_rights,
};
use super::cdt::{
    CDT, CapDerivationTree, CdtPrincipal, MAX_CDT_NODES, MAX_CDT_PRINCIPALS, principal_key,
};
use super::cnode::CNode;
use super::transfer_policy::destination_cnode_allows_insert;
use super::untyped::{UntypedMemory, UntypedProvenance};
use crate::dma_domain::{DmaDomainError, DmaDomainObject, MAX_DMA_DOMAINS};
#[cfg(test)]
use crate::pci::device::Bdf;
#[cfg(test)]
use crate::platform::broker::authority::DeviceAttachmentId;
#[cfg(test)]
use crate::platform::broker::error::BrokerError;
#[cfg(test)]
use crate::platform::broker::policy::{
    IommuAcsEvidence, IommuAssignmentInput, IommuAssignmentResult, IommuUnsafeCapabilities,
};
#[cfg(test)]
use crate::platform::device_tree::DeviceId;
#[cfg(test)]
use crate::platform::interrupt::PciBdf;
#[cfg(test)]
use crate::platform::iommu_wiring::{DeviceProtection, resolve_protection};
// PHASE2_BROKER lives in `platform::wiring`, which the kernel compiles
// only under `r02b-i1-logical-topology`; the host harness mounts wiring
// unconditionally, so `test` covers the host path.
#[cfg(any(test, feature = "r02b-i1-logical-topology"))]
use crate::platform::wiring::PHASE2_BROKER;
#[cfg(test)]
use crate::platform::wiring::PHASE2_STATE;
use crate::vm::{
    self, GmemBackendState, GuestMemoryObject, VcpuLatch, VcpuObject, VmBackendState, VmLifecycle,
    VmObject, VmmBackend, VmmError,
};

/// R0.6 B1 host-test override: a `spin::Once<Phase2PlatformState>` cannot be
/// reset between sequential tests, so B1 installs a synthetic `DeviceTree`
/// directly when exercising `dma_domain_attach_device`.  Production builds
/// never compile this.
#[cfg(test)]
pub(crate) static B1_TEST_DEVICE_TREE: Mutex<
    Option<&'static crate::platform::device_tree::DeviceTree<512>>,
> = Mutex::new(None);

/// R-19-1 (§1.3): a registry slot whose generation reached `u32::MAX` is
/// retired and never reallocated.
const GEN_RETIRED: u32 = u32::MAX;

/// R-19-2 (§2.3) parent reference — the untyped instance this object was
/// carved from. Stored in every registry slot header so every retype target
/// (Endpoint, Notification, CNode, Tcb, Frame, IoMem) carries exact parent
/// identity without per-object-type duplication.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ParentRef {
    /// Kernel-provisioned outside any untyped (bootstrap CNodes, and test
    /// fixtures created directly in the registry).
    None,
    /// Index into the `untypeds` table (1-based) plus that slot's generation.
    /// The generation makes the reference exact across slot reuse.
    Untyped { index: u16, generation: u32 },
}

/// R-19-1 (§1.3): registry slot header. Replaces the bare `Option<T>`
/// tables; the `generation` distinguishes the instance currently occupying
/// the slot from any previous or future occupant.
struct RegistrySlot<T> {
    /// Epoch of the current (or, when `object` is `None`, the previous)
    /// occupant. Bumped on allocate, never on free.
    pub(crate) generation: u32,
    /// R-19-2: back-reference to the source untyped (stub in 19.3).
    parent: ParentRef,
    /// The kernel object, or `None` when the slot is free.
    pub(crate) object: Option<T>,
}

impl<T> RegistrySlot<T> {
    /// Initial slot state. The `const { ... }` block is used so
    /// `CapabilitySpace::new()` can construct the static arrays without
    /// requiring `RegistrySlot<T>: Copy`.
    const fn empty() -> Self {
        Self {
            generation: 0,
            parent: ParentRef::None,
            object: None,
        }
    }

    /// True if this slot is currently occupied and names `parent` as its
    /// source untyped. Used by the R-19-2 reclaim scan (§2.4 clause 3).
    fn has_parent(&self, parent: ParentRef) -> bool {
        self.object.is_some() && self.parent == parent
    }
}

const ROOT_CNODE_RADIX_BITS: u8 = 12;
// F1 (PLAN-PHASE8 8.5): the bootstrap root slot layout is a wire contract
// with `init` — single source of truth in veridian-shared::slot_layout.
const ROOT_SELF_SLOT: usize = veridian_shared::slot_layout::BOOTSTRAP_ROOT_SELF_SLOT as usize;
const ROOT_UNTYPED_SLOT: usize = veridian_shared::slot_layout::BOOTSTRAP_ROOT_UNTYPED_SLOT as usize;
const ROOT_IOPORT_SLOT: usize = veridian_shared::slot_layout::BOOTSTRAP_ROOT_IOPORT_SLOT as usize;
const ROOT_INTERRUPT_SLOT: usize =
    veridian_shared::slot_layout::BOOTSTRAP_ROOT_INTERRUPT_SLOT as usize;
const ROOT_FRAME_UNTYPED_SLOT: usize =
    veridian_shared::slot_layout::BOOTSTRAP_ROOT_FRAME_UNTYPED_SLOT as usize;
const ROOT_SPAWN_UNTYPED_SLOT: usize =
    veridian_shared::slot_layout::BOOTSTRAP_ROOT_SPAWN_UNTYPED_SLOT as usize;
const ROOT_POLICY_SLOT: usize = veridian_shared::slot_layout::BOOTSTRAP_ROOT_POLICY_SLOT as usize;
// 4 MiB pools: PMM fragmentation at INIT bootstrap time cannot guarantee an
// order-11 (8 MiB) buddy block, so orders stay at the buddy-safe maximum.
const BOOTSTRAP_UNTYPED_ORDER: usize = 10; // 4 MiB
const FRAME_UNTYPED_ORDER: usize = 10; // 4 MiB
const ENDPOINT_OBJECT_SIZE_BITS: u8 = 6; // 64 bytes logical object size
const NOTIFICATION_OBJECT_SIZE_BITS: u8 = 6; // 64 bytes logical object size
const TCB_OBJECT_SIZE_BITS: u8 = 11; // 2 KiB logical TCB object size
const FRAME_OBJECT_SIZE_BITS_4K: u8 = 12;
const MIN_CNODE_RADIX_BITS: u8 = 4;
const MAX_CNODE_RADIX_BITS: u8 = 12;
const MAX_CSPACE_WALK_DEPTH: usize = 8;
const MAX_MAPPINGS: usize = 4;

/// Bootstrap distribution profile for a new process root CSpace (ADR-0005).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RootCspaceProfile {
    /// Self CNode + one bootstrap Untyped. Enough for a process to retype
    /// its own objects; all further authority arrives by explicit
    /// mint/IPC grant.
    Minimal,
    /// System-manager grant: additionally the global authority mint
    /// sources (IoPort 0..65535, Interrupt 0..255, Policy), the frame
    /// Untyped, and the reserved/MMIO and framebuffer regions. Reserved
    /// for the kernel loader's directly-loaded system process (init).
    SystemManager,
}

const MAX_REGISTRY_CNODES: usize = 256;
// Lane-09: the CDT quota table is indexed by root-CNode slot id — the
// two bounds must never drift apart.
const _: () = assert!(
    MAX_REGISTRY_CNODES == MAX_CDT_PRINCIPALS,
    "CDT quota table must cover every possible root-CNode principal"
);
const MAX_REGISTRY_UNTYPEDS: usize = 256;
const MAX_REGISTRY_ENDPOINTS: usize = 256;
const MAX_REGISTRY_NOTIFICATIONS: usize = 256;
const MAX_REGISTRY_TCBS: usize = 256;
const MAX_REGISTRY_FRAMES: usize = 12288;
// R0.5 (Phase 14 / A1): Vm-family object registries — capacities live in
// crate::vm so the object model and the registry share one bound.
const MAX_REGISTRY_VMS: usize = vm::MAX_VMS;
const MAX_REGISTRY_VCPUS: usize = vm::MAX_VCPUS;
const MAX_REGISTRY_GMEMS: usize = vm::MAX_GMEMS;
// R0.6 (Phase 18 / A1): DmaDomain object registry.
const MAX_REGISTRY_DMA_DOMAINS: usize = MAX_DMA_DOMAINS;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FrameMapping {
    pub vspace_root: PhysAddr,
    pub user_vaddr: u64,
    pub map_flags: u64,
    /// L13-6: generation-exact `(id, generation)` handle of the mapping
    /// CSpace's root — the bare id aliased a recycled slot to the
    /// `SYS_FRAME_UNMAP`/`SYS_FRAME_PROTECT` share gate.
    pub mapper_cspace_root: ObjectHandle,
}

#[derive(Clone)]
pub struct FrameObject {
    phys_base: PhysAddr,
    size_bits: u8,
    /// L13-6: the retype-stamped generation-exact owner handle (the
    /// `OWNER_ROOT_NONE` sentinel for kernel/test-minted objects).
    owner_cspace_root: ObjectHandle,
    mappings: [Option<FrameMapping>; MAX_MAPPINGS],
    /// R0.6 (Phase 18): number of live DmaDomain mappings referencing
    /// this frame. The frame is not reclaimed while this is non-zero.
    dma_ref_count: u32,
    /// R-19-2: for directly-provisioned frames, the PMM order to use when
    /// the frame is returned. Carved frames (parent `Untyped`) leave this
    /// `None` because the parent untyped owns the whole range.
    pmm_order: Option<u8>,
}

impl FrameObject {
    pub(crate) fn phys_base(&self) -> PhysAddr {
        self.phys_base
    }

    pub(crate) fn size_bits(&self) -> u8 {
        self.size_bits
    }

    pub(crate) fn owner_cspace_root(&self) -> ObjectHandle {
        self.owner_cspace_root
    }

    pub(crate) fn mappings(&self) -> &[Option<FrameMapping>; MAX_MAPPINGS] {
        &self.mappings
    }

    pub(crate) fn dma_ref_count(&self) -> u32 {
        self.dma_ref_count
    }

    /// R-19-2: recorded PMM order for a directly-provisioned frame;
    /// `None` when the frame is carved from an untyped.
    pub(crate) fn pmm_order(&self) -> Option<u8> {
        self.pmm_order
    }

    /// Record a live `vspace_root`+`user_vaddr` translation of this frame.
    ///
    /// SEC-15: returns false — no record written — when the fixed-size
    /// `MAX_MAPPINGS` table is full. Callers MUST treat a false return as
    /// a hard failure and roll the PTE back: a mapping the table cannot
    /// record is invisible to `SYS_FRAME_UNMAP`, `unmap_frame_translations`
    /// and `drop_dead_vspace_records`, so it would outlive the frame's own
    /// reclamation and leave a stale PTE wired to a recycled physical page.
    /// (Pre-gate with `mappings_table_full` inside the same CAP_SPACE hold —
    /// under that hold the table cannot change, so a false return after a
    /// passed pre-check is unreachable but must still fail closed.)
    pub(crate) fn mappings_table_full(&self) -> bool {
        self.mappings.iter().all(Option::is_some)
    }

    pub(crate) fn add_mapping(
        &mut self,
        vspace_root: PhysAddr,
        user_vaddr: u64,
        map_flags: u64,
        mapper_cspace_root: ObjectHandle,
    ) -> bool {
        let mapping = FrameMapping {
            vspace_root,
            user_vaddr,
            map_flags,
            mapper_cspace_root,
        };
        for slot in self.mappings.iter_mut() {
            if slot.is_none() {
                *slot = Some(mapping);
                return true;
            }
        }
        false
    }

    pub(crate) fn remove_mapping_exact(&mut self, mapping: FrameMapping) -> bool {
        for slot in self.mappings.iter_mut() {
            if let Some(m) = slot {
                if *m == mapping {
                    *slot = None;
                    return true;
                }
            }
        }
        false
    }

    pub(crate) fn update_mapping_flags(&mut self, mapping: FrameMapping, new_flags: u64) -> bool {
        for slot in self.mappings.iter_mut() {
            if let Some(m) = slot {
                if *m == mapping {
                    m.map_flags = new_flags;
                    return true;
                }
            }
        }
        false
    }
}

#[derive(Clone, Copy)]
pub(crate) struct TcbObject {
    _phys_base: PhysAddr,
    _size_bits: u8,
    priority: u8,
    bound_thread_idx: Option<usize>,
    /// L13-5: generation stamp of the bound scheduler thread, sampled from
    /// `Tcb::generation` at bind time. The bare `bound_thread_idx` alone is
    /// a stale-alias hazard: a `THREADS` slot is recycled on death, so a
    /// TCB object held in a surviving (sibling) CSpace could otherwise keep
    /// naming whatever thread next occupies the slot. Resolution is
    /// generation-exact — the same REV-06 discipline the IPC wait queues
    /// already apply to `(idx, generation)` peers. Generation 0 is the
    /// never-bound/absent sentinel: production threads get a monotonic
    /// generation ≥ 1 (`Tcb::new`), so a binding stamped while the slot is
    /// empty can never alias a real thread.
    bound_thread_gen: u64,
}

impl TcbObject {
    pub(crate) fn priority(&self) -> u8 {
        self.priority
    }

    pub(crate) fn set_priority(&mut self, priority: u8) {
        self.priority = priority;
    }

    pub(crate) fn bound_thread_idx(&self) -> Option<usize> {
        self.bound_thread_idx
    }

    /// L13-5: the stamped `(idx, generation)` identity of the bound thread.
    pub(crate) fn bound_thread(&self) -> Option<(usize, u64)> {
        self.bound_thread_idx
            .map(|idx| (idx, self.bound_thread_gen))
    }

    /// Bind to the thread currently occupying `idx`, stamping its
    /// scheduler generation. Lock order: callers hold CAP_SPACE (the
    /// TCB object lives in the registry) and this call takes THREADS —
    /// CAP_SPACE → THREADS is the lawful direction.
    pub(crate) fn bind_thread(&mut self, idx: usize) {
        self.bound_thread_idx = Some(idx);
        self.bound_thread_gen =
            crate::sched::scheduler::with_tcb_mut(idx, |tcb| tcb.generation).unwrap_or(0);
    }

    pub(crate) fn unbind_thread(&mut self) {
        self.bound_thread_idx = None;
        self.bound_thread_gen = 0;
    }

    /// L13-5: live-binding probe. Returns the bound index only while the
    /// stamped `(idx, generation)` still names the resident thread; a
    /// stale binding (target died, slot recycled) is lazily cleared —
    /// tombstoning it — and `None` is returned, which makes the TCB
    /// object re-bindable without REVOKE (re-issue policy: a dead
    /// binding imposes no steal, matching the never-driven VirtIO
    /// re-issue rule).
    pub(crate) fn bound_thread_live_idx(&mut self) -> Option<usize> {
        let (idx, bound_gen) = self.bound_thread()?;
        let live = crate::sched::scheduler::with_tcb_mut(idx, |tcb| tcb.generation == bound_gen)
            .unwrap_or(false);
        if live {
            Some(idx)
        } else {
            self.unbind_thread();
            None
        }
    }
}

/// Global capability-space/object registry.
/// IPC-CC: an IPC capability transfer validated and CDT-derived by
/// [`CapabilitySpace::prepare_ipc_deposit`] but not yet visible in the
/// receiver CSpace. It must be consumed by `publish_ipc_deposit` or
/// `abort_ipc_deposit` inside the same `CAP_SPACE` hold that prepared it.
#[must_use = "a prepared IPC deposit must be published or aborted"]
pub(crate) struct PreparedIpcDeposit {
    receiver_root: ObjectHandle,
    derived: [Option<Capability>; 3],
    slots: [u64; 3],
    count: usize,
}

impl PreparedIpcDeposit {
    /// The receiver slots the caps land in iff the delivery commits.
    pub(crate) fn slots(&self) -> [u64; 3] {
        self.slots
    }

    pub(crate) fn count(&self) -> usize {
        self.count
    }
}

pub static CAP_SPACE: Mutex<CapabilitySpace> = Mutex::new(CapabilitySpace::new());

pub struct CapabilitySpace {
    cnodes: [RegistrySlot<CNode>; MAX_REGISTRY_CNODES],
    untypeds: [RegistrySlot<UntypedMemory>; MAX_REGISTRY_UNTYPEDS],
    endpoints: [RegistrySlot<IpcEndpoint>; MAX_REGISTRY_ENDPOINTS],
    notifications: [RegistrySlot<Notification>; MAX_REGISTRY_NOTIFICATIONS],
    tcbs: [RegistrySlot<TcbObject>; MAX_REGISTRY_TCBS],
    frames: [RegistrySlot<FrameObject>; MAX_REGISTRY_FRAMES],
    vms: [RegistrySlot<VmObject>; MAX_REGISTRY_VMS],
    vcpus: [RegistrySlot<VcpuObject>; MAX_REGISTRY_VCPUS],
    gmems: [RegistrySlot<GuestMemoryObject>; MAX_REGISTRY_GMEMS],
    dma_domains: [RegistrySlot<DmaDomainObject>; MAX_REGISTRY_DMA_DOMAINS],
    /// R-19-3 §3.7: persistent cursor for the bounded orphan sweep —
    /// flat index over all registry tables, wrapping around.
    orphan_cursor: usize,
}

/// Total registry slots across all ten tables: the flat index space the
/// orphan sweep's persistent cursor walks.
const REGISTRY_SLOTS_TOTAL: usize = MAX_REGISTRY_CNODES
    + MAX_REGISTRY_UNTYPEDS
    + MAX_REGISTRY_ENDPOINTS
    + MAX_REGISTRY_NOTIFICATIONS
    + MAX_REGISTRY_TCBS
    + MAX_REGISTRY_FRAMES
    + MAX_REGISTRY_VMS
    + MAX_REGISTRY_VCPUS
    + MAX_REGISTRY_GMEMS
    + MAX_REGISTRY_DMA_DOMAINS;

/// R-19-3 §3.7: registry slots visited per destroy-triggered sweep call.
/// Bounded so the destroy path's worst case stays O(budget); the whole
/// registry is covered every `REGISTRY_SLOTS_TOTAL / budget` invocations.
const ORPHAN_SWEEP_BUDGET: usize = 256;

/// R-19-3 §3.5: the deferred-quiesce queue. Bounded by construction — at
/// most one entry per `DmaDomain` — and keyed by registry SLOT ID
/// (ruling 11 / REV-07): a stale generation at the same slot is replaced
/// or purged, never a second entry (§3.11/7's stale-entry drop on drain
/// stays as the second line of defence). Only `DomainNotEligible` pins
/// enqueue; other retained reasons (e.g. `VcpuInFlight`) stay
/// retained-only and are retried by the orphan sweep — the queue is
/// quiesce-shaped, not a generic retry.
static PENDING_RECLAIM: Mutex<heapless::Vec<(ObjectHandle, PinReason), MAX_DMA_DOMAINS>> =
    Mutex::new(heapless::Vec::new());

/// L07 revoke-drain: waiters popped by `free_residual_object` while it
/// tears down an endpoint or notification that still has threads parked
/// on it. The typed error is stamped under the CAP_SPACE hold (the same
/// place `fail_dead_server_endpoints` stamps), but the unblock touches
/// ready queues and must run only after the hold drops — every reclaim
/// entry point calls `drain_ipc_wakes` on its way out, on success and
/// error paths alike, so a partially-completed teardown still wakes
/// what it stamped. Bounded by construction: every live waiter is a
/// distinct TCB slot, so the queue can never exceed MAX_THREADS.
static PENDING_IPC_WAKES: Mutex<
    heapless::Vec<
        crate::ipc::endpoint::PoppedPeer,
        { crate::sched::scheduler::MAX_THREADS },
    >,
> = Mutex::new(heapless::Vec::new());

/// L07: generation-gated unblock of every waiter a reclaim pass popped
/// from a dying endpoint/notification. Runs with NO CAP_SPACE hold —
/// the collect-then-unblock counterpart of `free_residual_object`'s
/// stamping (same discipline as `fail_dead_server_endpoints` and the
/// IPC-timeout purge): never take a ready-queue lock while holding
/// CAP_SPACE.
pub fn drain_ipc_wakes() {
    let woken = core::mem::take(&mut *PENDING_IPC_WAKES.lock());
    for peer in woken {
        crate::sched::scheduler::unblock_thread_at_gen(peer.idx, Some(peer.generation));
    }
}

// ---------------------------------------------------------------------------
// F-10 — `SYS_CNODE_REVOKE` REVOKE-right check, option (b).
//
// docs/hark-security-findings-c3073c1.md §F-10 staged the check:
// (1) log-only audit (done, 49f3d203b); (2) mint-mask review -> replaced by
// design option (b); (3) refuse. Option (b): `CapRights::REVOKE` is
// required only for a SUBTREE revoke (the target has live CDT
// descendants). A leaf delete (no descendants) removes only the caller's
// own authority and stays allowed without REVOKE, so the ADR-0005
// WRITE-only self-TCB mint and the spawn_exit/hello exit contract keep
// working. A refused revoke is counted, its identity captured under the
// CAP_SPACE hold, and logged after the hold drops. The check lives ONLY
// in `revoke_cap_in_slot_audited` (the user-authority path behind
// SYS_CNODE_REVOKE); kernel-internal CDT revokes (abort/prepare/publish
// IPC deposit undo, move rollback, reclaim_pass teardown) call
// `cdt.revoke` directly and are never gated.
// ---------------------------------------------------------------------------

/// F-10: one REFUSED subtree revoke (target has live CDT descendants and
/// lacks `CapRights::REVOKE`). Leaf deletes without REVOKE are allowed and
/// not recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RevokeAudit {
    /// Root CNode id of the caller's CSpace (identifies the component).
    pub root_cnode: u64,
    /// The CPtr (root-CNode slot) passed in RDI.
    pub slot: u64,
    /// Target cap's type.
    pub cap_type: CapType,
    /// Target cap's raw rights bits (REVOKE = 0x10 absent by definition).
    pub rights: u32,
    /// Target cap's badge (minted endpoint/notification caps).
    pub badge: u64,
    /// CDT depth of the target node: 0 = original (retype/bootstrap),
    /// >0 = derived (mint / copy / IPC deposit / spawn install).
    pub cdt_depth: u32,
    /// Live direct CDT children of the target at check time (> 0 by
    /// definition: F-10 option (b) only records SUBTREE revokes — a
    /// REVOKE-less leaf self-delete is allowed and never recorded).
    pub live_children: u32,
}

/// F-10 audit: every revoke that passed slot + CDT-generation validation
/// (i.e. would reach the sweep today).
static F10_REVOKE_CHECKED: AtomicU64 = AtomicU64::new(0);
/// F-10: subset of `F10_REVOKE_CHECKED` refused as a subtree revoke
/// without REVOKE (option (b)).
static F10_WOULD_REFUSE: AtomicU64 = AtomicU64::new(0);

/// F-10 (sweep half): revokes whose slot sweep went through the CNode-pool
/// reverse index (O(subtree)).
static F10_SWEEP_INDEXED: AtomicU64 = AtomicU64::new(0);
/// F-10 (sweep half): revokes that took the full O(all slots) sweep — the
/// index could not answer exactly (stale flag, multiply-held node, unknown
/// slot).
static F10_SWEEP_FULL: AtomicU64 = AtomicU64::new(0);

/// F-10: object-reference checks (`live_cap_names_object`) answered by the
/// empty-bucket prefilter / by the verified bucket hint / by the full scan.
static F10_REF_PROBE_EMPTY: AtomicU64 = AtomicU64::new(0);
static F10_REF_PROBE_HINT: AtomicU64 = AtomicU64::new(0);
static F10_REF_PROBE_SCAN: AtomicU64 = AtomicU64::new(0);

/// F-10: `(empty, hint, scan)` object-reference checks since boot.
pub fn f10_ref_probe_counts() -> (u64, u64, u64) {
    (
        F10_REF_PROBE_EMPTY.load(Ordering::Relaxed),
        F10_REF_PROBE_HINT.load(Ordering::Relaxed),
        F10_REF_PROBE_SCAN.load(Ordering::Relaxed),
    )
}

/// F-10: `(indexed, full)` revoke sweeps since boot.
pub fn f10_sweep_counts() -> (u64, u64) {
    (
        F10_SWEEP_INDEXED.load(Ordering::Relaxed),
        F10_SWEEP_FULL.load(Ordering::Relaxed),
    )
}

// The reverse index in `cnode.rs` must cover every CDT node id.
const _: () = assert!(
    super::cnode::CDT_SLOT_INDEX_NODES == MAX_CDT_NODES,
    "CNode slot index must cover every CDT node id"
);

/// F-10: host-test switch forcing the reference full sweep — the
/// equivalence suite runs the same fixture both ways and compares.
#[cfg(test)]
static F10_FORCE_FULL_SWEEP: AtomicBool = AtomicBool::new(false);

#[cfg(test)]
pub(crate) fn f10_set_force_full_sweep(v: bool) {
    F10_FORCE_FULL_SWEEP.store(v, Ordering::Relaxed);
}

#[cfg(test)]
fn f10_force_full_sweep() -> bool {
    F10_FORCE_FULL_SWEEP.load(Ordering::Relaxed)
}

#[cfg(not(test))]
#[inline(always)]
fn f10_force_full_sweep() -> bool {
    false
}

/// F-10: an insert whose CDT edge is not PROVEN live raises the CNode
/// slot-index stale flag, so the next `SYS_CNODE_REVOKE` takes the full
/// sweep — which, like the original sweep, removes a dead-edge cap no
/// matter which revoke runs next. Production inserts always carry a live
/// edge (fresh root / derive / validated IPC deposit / move of a live
/// cap); this keeps a funnel bypass or a crafted host fixture from
/// making the indexed sweep diverge. `try_lock`: if CDT is already held
/// (by this CPU, inside a CAP_SPACE hold) the edge is not checked and the
/// flag is raised conservatively — a slower sweep, never a wrong one.
fn f10_note_inserted_edge(cap: &Capability) {
    if cap.cdt_node == CDT_NODE_NONE {
        return;
    }
    let live = CDT
        .try_lock()
        .is_some_and(|cdt| cdt.is_valid_at(cap.cdt_node, cap.cdt_gen));
    if !live {
        super::cnode::cdt_slot_index_mark_stale();
    }
}

/// F-10: output of one revoke sweep (see `revoke_sweep_take`).
struct RevokeSweep {
    root_cnode_id: u64,
    removed_ioport: bool,
    omitted: usize,
    candidates: heapless::Vec<(CapType, ObjectHandle), 256>,
}

impl RevokeSweep {
    fn new(root_cnode_id: u64) -> Self {
        Self {
            root_cnode_id,
            removed_ioport: false,
            omitted: 0,
            candidates: heapless::Vec::new(),
        }
    }
}

/// F-10: lock-owned (BSS) worklists of the indexed sweep — up to
/// `MAX_CDT_NODES` entries, far too large for a kernel stack. Locked only
/// inside `revoke_sweep_indexed`, under CAP_SPACE → CDT; it takes the
/// CNode pool lock inside (order CAP_SPACE → CDT → scratch → pool).
struct SweepScratch {
    pool_slots: [u32; MAX_CDT_NODES],
    keys: [u64; MAX_CDT_NODES],
    ranges: [(u32, u32, u32); MAX_REGISTRY_CNODES],
}

static F10_SWEEP_SCRATCH: Mutex<SweepScratch> = Mutex::new(SweepScratch {
    pool_slots: [0; MAX_CDT_NODES],
    keys: [0; MAX_CDT_NODES],
    ranges: [(0, 0, 0); MAX_REGISTRY_CNODES],
});

/// F-10 audit: distinct `(root, slot, type, rights, depth)` keys already
/// logged — repeat hits (loader recycle loops, row reaps) only bump the
/// counter so the audit cannot flood serial. Overflow falls back to
/// power-of-two sampling.
const F10_SEEN_MAX: usize = 64;
static F10_SEEN: Mutex<heapless::Vec<(u64, u64, u8, u32, u32), F10_SEEN_MAX>> =
    Mutex::new(heapless::Vec::new());

/// F-10: typed refusal of `revoke_cap_in_slot` (option b) — the target
/// has live CDT descendants and lacks `CapRights::REVOKE`. Surfaces as
/// `u64::MAX` at the SYS_CNODE_REVOKE arm, like every other cap-rights
/// refusal (no new ABI code). Nothing was revoked or swept.
pub const F10_ERR_SUBTREE_REVOKE_NEEDS_REVOKE: &str =
    "subtree revoke requires REVOKE right on target capability";

/// F-10: `(revokes checked, refused)` since boot.
pub fn f10_revoke_audit_counts() -> (u64, u64) {
    (
        F10_REVOKE_CHECKED.load(Ordering::Relaxed),
        F10_WOULD_REFUSE.load(Ordering::Relaxed),
    )
}

/// F-10 option (b), decided 2026-10-25: the `REVOKE` right is required
/// only for a SUBTREE revoke — the target has at least one live CDT
/// descendant (`live_children > 0`). Deleting a leaf (no descendants) is
/// a pure self-delete of the holder's own authority and stays allowed
/// without REVOKE (seL4 `Delete` vs `Revoke` split). This keeps the
/// ADR-0005 WRITE-only self-TCB mint and the `spawn_exit`/`hello` exit
/// contract (revoke slot 0 before `SYS_PROCESS_EXIT`). Kept separate so
/// the host suite pins the exact predicate.
pub(crate) fn f10_subtree_revoke_refused(cap: &Capability, live_children: usize) -> bool {
    live_children > 0 && !cap.has_right(CapRights::REVOKE)
}

#[cfg(test)]
pub(crate) fn f10_reset_audit_for_test() {
    F10_REVOKE_CHECKED.store(0, Ordering::Relaxed);
    F10_WOULD_REFUSE.store(0, Ordering::Relaxed);
    F10_SEEN.lock().clear();
    F10_SUMMARY_NEXT.store(1, Ordering::Relaxed);
}

/// F-10: log one refused-revoke record. Runs with NO CAP_SPACE hold.
/// Returns whether a line was emitted (host tests pin the dedup).
pub(crate) fn f10_emit(rec: &RevokeAudit, caller_idx: Option<usize>) -> bool {
    let total = F10_WOULD_REFUSE.load(Ordering::Relaxed);
    let key = (
        rec.root_cnode,
        rec.slot,
        rec.cap_type as u8,
        rec.rights,
        rec.cdt_depth,
    );
    let first = {
        let mut seen = F10_SEEN.lock();
        if seen.iter().any(|k| *k == key) {
            false
        } else {
            // Full table: sample on powers of two of the global total.
            seen.push(key).is_ok() || total.is_power_of_two()
        }
    };
    if !first {
        return false;
    }
    let (tidx, name) = f10_caller_name(caller_idx);
    crate::serial_println!(
        "[F10] refused subtree CNODE_REVOKE without REVOKE n={}/{} thread={} name={} root={} slot={} type={} rights={:#x} depth={} children={} badge={:#x}",
        total,
        F10_REVOKE_CHECKED.load(Ordering::Relaxed),
        tidx,
        name.as_str(),
        rec.root_cnode,
        rec.slot,
        rec.cap_type,
        rec.rights,
        rec.cdt_depth,
        rec.live_children,
        rec.badge,
    );
    true
}

/// F-10 audit: next power-of-two of `F10_REVOKE_CHECKED` at which the
/// running totals are printed — proves the revoke path ran (a boot with
/// zero refusal lines is otherwise indistinguishable from a boot
/// that never revoked). log2-bounded, so it can never flood serial.
static F10_SUMMARY_NEXT: AtomicU64 = AtomicU64::new(1);

/// F-10: print `checked/refused` totals when `checked` crosses
/// the next power of two. Runs with NO CAP_SPACE hold. Returns whether a
/// line was emitted.
pub(crate) fn f10_summary_tick() -> bool {
    let checked = F10_REVOKE_CHECKED.load(Ordering::Relaxed);
    let next = F10_SUMMARY_NEXT.load(Ordering::Relaxed);
    if checked < next {
        return false;
    }
    let bumped = checked.checked_next_power_of_two().unwrap_or(u64::MAX);
    let bumped = if bumped == checked { checked.saturating_mul(2) } else { bumped };
    if F10_SUMMARY_NEXT
        .compare_exchange(next, bumped, Ordering::Relaxed, Ordering::Relaxed)
        .is_err()
    {
        return false;
    }
    let (indexed, full) = f10_sweep_counts();
    let (empty, hint, scan) = f10_ref_probe_counts();
    crate::serial_println!(
        "[F10] revoke totals: checked={} refused={} sweep_indexed={} sweep_full={} ref_empty={} ref_hint={} ref_scan={}",
        checked,
        F10_WOULD_REFUSE.load(Ordering::Relaxed),
        indexed,
        full,
        empty,
        hint,
        scan,
    );
    true
}

/// Caller thread index and (production only) its TCB name, copied out so
/// no scheduler lock is held while printing.
fn f10_caller_name(caller_idx: Option<usize>) -> (i64, heapless::String<32>) {
    let mut out: heapless::String<32> = heapless::String::new();
    let Some(idx) = caller_idx else {
        let _ = out.push_str("?");
        return (-1, out);
    };
    // Host builds (r01a-host) mount this file over a TCB facade with no
    // name field; only the bare-metal kernel reads it.
    // try_lock only: a diagnostic must never spin on a scheduler lock.
    #[cfg(target_os = "none")]
    {
        if let Some(slot) = crate::sched::scheduler::THREADS.get(idx) {
            if let Some(guard) = slot.try_lock() {
                if let Some(entry) = guard.as_ref() {
                    let _ = out.push_str(entry.tcb.name());
                }
            }
        }
    }
    if out.is_empty() {
        let _ = out.push_str("?");
    }
    (idx as i64, out)
}

/// R-19-3 §3.11/5: drain re-entrance guard — checked, never blocked on.
/// The drain itself re-enters `CAP_SPACE` per entry to free, so a drain
/// must never run from inside a reclaim pass (or an IRQ handler).
static DRAINING: AtomicBool = AtomicBool::new(false);

/// REV-03 / ruling 10-11: generic orphan-work signal. Set whenever
/// reclaim work is deferred outside the domain quiesce queue: a
/// candidate/worklist push truncated, a non-domain pin retained an
/// object, an enqueue was refused, or a sweep/drain retained something.
/// Cleared only when a drain-side sweep completes a full registry
/// revolution retaining nothing — until then every ratified drain point
/// keeps sweeping.
///
/// NEW-3: the signal is one atomic word — bit 0 = pending, the rest an
/// epoch. Setters (`mark_orphan_work`) CAS pending|=1 AND epoch+=1
/// atomically, so a set can never land between a drainer's
/// revolution-start snapshot and its clean-revolution clear: the clear
/// is a `compare_exchange` on the snapshot and fails if any set ran
/// meanwhile (behind the cursor included — SMP-safe).
static ORPHAN_STATE: AtomicU64 = AtomicU64::new(0);

/// Signal deferred orphan work — set the pending bit and bump the epoch
/// in a single CAS so the mark is atomic with the epoch.
fn mark_orphan_work() {
    let _ = ORPHAN_STATE.fetch_update(
        Ordering::AcqRel,
        Ordering::Acquire,
        |state| Some((state | 1).wrapping_add(2)),
    );
}


/// NEW-3 test seam (host only): inject a mid-revolution set inside the
/// drain loop — the revolution's clean-clear CAS must fail and the
/// pending bit must survive.
#[cfg(test)]
static TEST_ORPHAN_MIDREV: AtomicBool = AtomicBool::new(false);

/// REV-09 test seams (host only): force a `reclaim_pass` internal error
/// and a free-helper refusal — both must surface as retained work, never
/// clean success.
#[cfg(test)]
static TEST_RECLAIM_PASS_ERR: AtomicBool = AtomicBool::new(false);
#[cfg(test)]
static TEST_FREE_HELPER_FAIL: AtomicBool = AtomicBool::new(false);

/// REV-07: the enqueue reports its outcome — a dropped push is never
/// silent, and slot-keyed occupancy distinguishes "same entry" from
/// "replaced a stale generation".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EnqueueOutcome {
    /// Fresh entry queued.
    Queued,
    /// The exact handle is already queued.
    AlreadyQueued,
    /// The slot held an entry for a different generation — replaced in
    /// place (the old one was stale by construction of the callers, which
    /// only enqueue generation-verified handles).
    ReplacedStale,
    /// Queue capacity refused — `ORPHAN_STATE` is marked so the
    /// generic sweep becomes the fallback.
    CapacityRefused,
}

/// R-19-3 §3.5: queue a retained domain for the deferred kernel quiesce.
/// Occupancy is keyed by `handle.id` — one entry per registry slot.
/// A refused push marks `ORPHAN_STATE` (REV-03 fallback).
pub(crate) fn enqueue_pending_reclaim(
    handle: ObjectHandle,
    reason: PinReason,
) -> EnqueueOutcome {
    let mut queue = PENDING_RECLAIM.lock();
    if let Some(pos) = queue.iter().position(|(h, _)| h.id == handle.id) {
        if queue[pos].0 == handle {
            return EnqueueOutcome::AlreadyQueued;
        }
        queue[pos] = (handle, reason);
        return EnqueueOutcome::ReplacedStale;
    }
    // REV-08: an entry claimed by an in-flight drainer is owned work —
    // the same generation must not re-enter the queue behind its back.
    // A DIFFERENT generation still enqueues: the claimed entry is stale
    // and will drop itself when its drainer revalidates.
    if CLAIMED_RECLAIM.lock().iter().any(|h| *h == handle) {
        return EnqueueOutcome::AlreadyQueued;
    }
    if queue.push((handle, reason)).is_err() {
        mark_orphan_work();
        return EnqueueOutcome::CapacityRefused;
    }
    EnqueueOutcome::Queued
}

/// REV-08 / ruling 12: the claimed in-flight set — an entry leaves the
/// queue only through a claim and lives here until its drainer commits
/// or re-enqueues it. One entry per slot id; a claimed entry is never
/// re-claimed by a second drainer (`DRAINING` + this set together).
static CLAIMED_RECLAIM: Mutex<heapless::Vec<ObjectHandle, MAX_DMA_DOMAINS>> =
    Mutex::new(heapless::Vec::new());

/// REV-07: ownership cleanup — every path that frees a domain purges the
/// slot's entries from both reclaim sets so a stale handle never
/// outlives the object it named.
fn purge_pending_reclaim(slot_id: u64) {
    {
        let mut queue = PENDING_RECLAIM.lock();
        if let Some(pos) = queue.iter().position(|(h, _)| h.id == slot_id) {
            queue.swap_remove(pos);
        }
    }
    {
        let mut claimed = CLAIMED_RECLAIM.lock();
        if let Some(pos) = claimed.iter().position(|h| h.id == slot_id) {
            claimed.swap_remove(pos);
        }
    }
}

/// REV-08 / ruling 12: a claimed drain entry's quiesce snapshot — the
/// ONLY state the unlocked body may see or mutate. `pre_lifecycle` is
/// the observed state the commit step compares before writeback, so a
/// concurrent transition (e.g. a fault quarantine) is never clobbered.
struct DmaDomainClaim {
    /// Lifecycle observed at claim time.
    pre_lifecycle: crate::dma_domain::DmaDomainLifecycle,
    /// `!domain.attached_devices.is_empty()` at claim time.
    has_attached_devices: bool,
    /// Already teardown-eligible at claim — the body is skipped.
    already_eligible: bool,
    /// Lifecycle the commit step writes back.
    post_lifecycle: crate::dma_domain::DmaDomainLifecycle,
    /// Containment flag the commit step writes back.
    post_containment_confirmed: bool,
}

/// What `claim_drain_entry` decided for a popped queue entry.
enum ClaimOutcome {
    /// Stale generation or re-authorized — the entry drops quietly.
    Drop,
    /// Live but not quiesceable right now — re-enqueue for a later
    /// retry (the popped entry is never lost).
    Retain,
    /// Claimed into the in-flight set — the caller runs the unlocked
    /// quiesce on this snapshot with no `CAP_SPACE` held.
    Claimed(DmaDomainClaim),
}

/// Ruling 12 quiesce body: takes ONLY a claimed snapshot — never the
/// cap space — so "no `CAP_SPACE`" is compile-time, not conventional
/// (the signature has no `&mut CapabilitySpace` and the body cannot
/// lock it). The body MUST stay non-blocking: no waits, no polls, no
/// hardware I/O. Hardware DTE re-point / IOTLB flush / bounded poll
/// require the IF=1 non-IRQ reclaim-thread context — open item G-19-1,
/// re-adjudicated before any `iommu-program` enablement; the hook is
/// structurally ready for it.
fn kernel_quiesce_dma_domain_unlocked(
    claim: &mut DmaDomainClaim,
) -> Result<(), DmaDomainError> {
    match claim.pre_lifecycle {
        crate::dma_domain::DmaDomainLifecycle::Quiesced => {
            claim.post_lifecycle = crate::dma_domain::DmaDomainLifecycle::Quiesced;
            claim.post_containment_confirmed = true;
            return Ok(());
        }
        crate::dma_domain::DmaDomainLifecycle::Created
        | crate::dma_domain::DmaDomainLifecycle::Active => {
            claim.post_lifecycle = crate::dma_domain::DmaDomainLifecycle::Quiescing;
        }
        _ => {
            return Err(DmaDomainError::InvalidState("DmaDomain not quiesceable"));
        }
    }

    // §3.2 step 1: re-point each attached device to the blocked context.
    // Hardware DTE/context programming is behind the `iommu-program`
    // gate; without a backend, any attached device is unprovable and
    // therefore fail-closed.
    if claim.has_attached_devices {
        claim.post_lifecycle = crate::dma_domain::DmaDomainLifecycle::Quarantined;
        claim.post_containment_confirmed = false;
        return Err(DmaDomainError::UnsupportedBackend(
            "quiesce: attached devices require iommu-program backend",
        ));
    }

    // §3.2 step 2/3: domain-scoped IOTLB invalidation and bounded poll.
    // With no attached devices there are no cached translations to
    // flush; the software state is already consistent.
    claim.post_lifecycle = crate::dma_domain::DmaDomainLifecycle::Quiesced;
    claim.post_containment_confirmed = true;
    Ok(())
}

/// F-16 (19.18b): detach re-point proof. Programs the IOMMU so the
/// device's DTE/context no longer points at the detaching domain's
/// second-level tables, then proves the invalidation sequence completed:
/// Intel — clear the context-table entry to not-present, then CCMD
/// context-cache invalidate + IOTLB global invalidate with bounded polls;
/// AMD-Vi — write the blocked (V=1, TV=0) DTE at the device-id slot, then
/// INVALIDATE_DEVTAB_ENTRY + INVALIDATE_IOMMU_PAGES + COMPLETION_WAIT
/// through the command ring with a polled completion store. See
/// `crate::iommu::detach_repoint_device`.
///
/// Fail-closed polarity is unchanged: any backend refusal (no covering
/// unit, out-of-table device id, flush timeout) propagates as
/// `UnsupportedBackend`, so the bookkeeping mutation that follows the
/// `?` in `dma_domain_detach_device` still cannot run without hardware
/// evidence. `_domain_id` is the cap-object id; per-DomainID-scoped
/// invalidation (rather than the global flush used here) is a documented
/// gap for verbs 68/69 — see docs/ring0/DMA_DETACH_REPOINT_CONTRACT.md.
#[cfg(feature = "iommu-program")]
#[allow(dead_code)] // caller is cfg(test)-gated until A-18-c lands
fn dma_detach_repoint_proven(
    device_id: crate::platform::DeviceId,
    _domain_id: u64,
) -> Result<(), DmaDomainError> {
    // Only PCI identities are DTE/context-addressable; a platform-namespace
    // device has no defined re-point on this backend pair.
    let pci = device_id
        .as_pci()
        .ok_or(DmaDomainError::UnsupportedBackend(
            "detach re-point requires a PCI device identity",
        ))?;
    let bdf = crate::pci::device::Bdf {
        segment: pci.segment(),
        bus: pci.bus(),
        device: pci.device(),
        function: pci.function(),
    };
    crate::iommu::detach_repoint_device(bdf).map_err(|err| match err {
        crate::iommu::IommuError::UnsupportedIommu => DmaDomainError::UnsupportedBackend(
            "no IOMMU unit covers the detaching device",
        ),
        _ => DmaDomainError::UnsupportedBackend(
            "DTE/context re-point or IOTLB flush did not complete",
        ),
    })
}

/// R-19-3 §3.5: opportunistic drain (ruling 5, option 3). Runs at the top
/// of `SYS_CNODE_REVOKE` / `SYS_PROCESS_EXIT`, BEFORE either takes
/// `CAP_SPACE` — never from a reclaim pass and never from an interrupt
/// handler (§3.11/5). Per entry: pop → §3.2 quiesce sequence (the
/// software-model lifecycle transition; hardware re-point/flush/poll stay
/// `iommu-program`-gated) → re-enter `CAP_SPACE` to free. A quiesce
/// failure leaves `Quarantined` with `containment_confirmed = false`,
/// which the existing A-16-5 gate already treats as a bounded leak.
pub(crate) fn drain_pending_reclaim() -> usize {
    if DRAINING.swap(true, Ordering::Acquire) {
        return 0;
    }
    let mut freed = 0usize;
    // Drain the entries present at call start into a batch first — a
    // re-enqueue mid-drain (failed quiesce) belongs to the NEXT drain
    // point; re-popping it here would loop forever on a permanently
    // non-eligible domain.
    let mut batch: heapless::Vec<(ObjectHandle, PinReason), MAX_DMA_DOMAINS> =
        heapless::Vec::new();
    loop {
        let next = PENDING_RECLAIM.lock().pop();
        let Some(entry) = next else {
            break;
        };
        if batch.push(entry).is_err() {
            break;
        }
    }
    for (handle, _reason) in batch.into_iter() {
        // REV-08 / ruling 12 — (a) CLAIM under CAP_SPACE: revalidate the
        // generation-exact handle, then move the entry to the claimed
        // in-flight set and release the lock.
        let mut snapshot = {
            let mut space = CAP_SPACE.lock();
            match space.claim_drain_entry(handle) {
                ClaimOutcome::Drop => continue,
                ClaimOutcome::Retain => {
                    let _ = enqueue_pending_reclaim(handle, PinReason::DomainNotEligible);
                    continue;
                }
                ClaimOutcome::Claimed(c) => c,
            }
        };
        // (b) QUIESCE with NO CAP_SPACE held — the body sees only the
        // claimed snapshot. Software-model: pure lifecycle transition,
        // non-blocking. Hardware steps stay `iommu-program`-gated
        // (G-19-1: they require an IF=1 non-IRQ context).
        let quiesced = snapshot.already_eligible
            || kernel_quiesce_dma_domain_unlocked(&mut snapshot).is_ok();
        // (c) REACQUIRE + REVALIDATE + FREE under CAP_SPACE.
        let done = {
            let mut space = CAP_SPACE.lock();
            space.complete_drain_entry(handle, snapshot, quiesced)
        };
        if done {
            freed += 1;
        }
    }
    // REV-03: generic orphan progress. While deferred non-domain work
    // exists, run bounded sweeps — a fresh CAP_SPACE hold per iteration —
    // until the cursor completes a full clean revolution (the flag
    // clears) or the invocation bound of REGISTRY_SLOTS_TOTAL visited
    // slots is hit. The sweep re-raises the flag whenever it retains
    // something, so persistent work survives to the next drain point.
    let mut visits = 0usize;
    let mut clean = 0usize;
    // NEW-3: the epoch snapshot at revolution start — the CAS clear only
    // succeeds when no setter ran meanwhile (a mid-revolution set bumps
    // the epoch and the pending bit survives for the next revolution).
    let mut rev_epoch = ORPHAN_STATE.load(Ordering::Acquire);
    while visits < REGISTRY_SLOTS_TOTAL && (ORPHAN_STATE.load(Ordering::Acquire) & 1) != 0 {
        let sweep = {
            let mut space = CAP_SPACE.lock();
            space.orphan_sweep(ORPHAN_SWEEP_BUDGET)
        };
        // L07 revoke-drain: the sweep may have freed an endpoint whose
        // waiters were stamped under that hold — wake them now.
        drain_ipc_wakes();
        visits += sweep.visited;
        freed += sweep.freed;
        if sweep.retained == 0 {
            clean += sweep.visited;
            if clean >= REGISTRY_SLOTS_TOTAL
                && ORPHAN_STATE
                    .compare_exchange(
                        rev_epoch,
                        rev_epoch & !1,
                        Ordering::AcqRel,
                        Ordering::Acquire,
                    )
                    .is_err()
            {
                clean = 0;
                rev_epoch = ORPHAN_STATE.load(Ordering::Acquire);
            }
        } else {
            clean = 0;
            rev_epoch = ORPHAN_STATE.load(Ordering::Acquire);
        }
    }
    DRAINING.store(false, Ordering::Release);
    // L13-T1: opportunistic VSpace-orphan pass on the same drain point —
    // records whose owner CSpace died without a matching destroy_vspace
    // are reclaimed here; a refused destroy keeps its record and a later
    // drain retries. Runs with no locks held; the sweep takes
    // CREATED_VSPACES / CAP_SPACE / PMM internally, in legal order.
    let _ = crate::mm::vmm::sweep_dead_owner_vspaces();
    // L13-2: same owner-death sweep for the IRQ binding table — a binding
    // whose notification cap is dead can never fire again; drop the slot
    // and mask its IOAPIC line so the table and the line do not leak.
    let _ = crate::syscall::abi::sweep_dead_irq_bindings();
    // L13-4: same owner-death sweep for the virtio handoff table — a
    // dead owner's entry must not keep live hardware DMA translations
    // onto freed/reused frames (unmap+flush precede observability).
    #[cfg(any(feature = "virtio", test))]
    let _ = crate::virtio::handoff::sweep_dead_virtio_devices();
    freed
}

impl CapabilitySpace {
    pub const fn new() -> Self {
        Self {
            cnodes: [const { RegistrySlot::empty() }; MAX_REGISTRY_CNODES],
            untypeds: [const { RegistrySlot::empty() }; MAX_REGISTRY_UNTYPEDS],
            endpoints: [const { RegistrySlot::empty() }; MAX_REGISTRY_ENDPOINTS],
            notifications: [const { RegistrySlot::empty() }; MAX_REGISTRY_NOTIFICATIONS],
            tcbs: [const { RegistrySlot::empty() }; MAX_REGISTRY_TCBS],
            frames: [const { RegistrySlot::empty() }; MAX_REGISTRY_FRAMES],
            vms: [const { RegistrySlot::empty() }; MAX_REGISTRY_VMS],
            vcpus: [const { RegistrySlot::empty() }; MAX_REGISTRY_VCPUS],
            gmems: [const { RegistrySlot::empty() }; MAX_REGISTRY_GMEMS],
            dma_domains: [const { RegistrySlot::empty() }; MAX_REGISTRY_DMA_DOMAINS],
            orphan_cursor: 0,
        }
    }

    fn slot<T>(table: &[RegistrySlot<T>], id: u64) -> Option<&RegistrySlot<T>> {
        if id == 0 {
            return None;
        }
        table.get((id - 1) as usize)
    }

    fn slot_mut<T>(table: &mut [RegistrySlot<T>], id: u64) -> Option<&mut RegistrySlot<T>> {
        if id == 0 {
            return None;
        }
        table.get_mut((id - 1) as usize)
    }

    fn get_object<T>(table: &[RegistrySlot<T>], id: u64) -> Option<&T> {
        Self::slot(table, id).and_then(|s| s.object.as_ref())
    }

    fn get_object_mut<T>(table: &mut [RegistrySlot<T>], id: u64) -> Option<&mut T> {
        Self::slot_mut(table, id).and_then(|s| s.object.as_mut())
    }

    fn alloc_object<T>(
        table: &mut [RegistrySlot<T>],
        value: T,
    ) -> Result<ObjectHandle, &'static str> {
        for (i, slot) in table.iter_mut().enumerate() {
            if slot.object.is_some() || slot.generation == GEN_RETIRED {
                continue;
            }
            let Some(next) = slot.generation.checked_add(1) else {
                slot.generation = GEN_RETIRED;
                continue;
            };
            slot.generation = next;
            slot.parent = ParentRef::None;
            slot.object = Some(value);
            return Ok(ObjectHandle {
                id: (i + 1) as u64,
                generation: next,
            });
        }
        Err("capability space table full")
    }

    fn alloc_cnode(&mut self, cnode: CNode) -> Result<ObjectHandle, &'static str> {
        Self::alloc_object(&mut self.cnodes, cnode)
    }

    pub(crate) fn alloc_untyped(
        &mut self,
        ut: UntypedMemory,
    ) -> Result<ObjectHandle, &'static str> {
        Self::alloc_object(&mut self.untypeds, ut)
    }

    fn alloc_endpoint(&mut self, ep: IpcEndpoint) -> Result<ObjectHandle, &'static str> {
        Self::alloc_object(&mut self.endpoints, ep)
    }

    fn alloc_notification(&mut self, notif: Notification) -> Result<ObjectHandle, &'static str> {
        Self::alloc_object(&mut self.notifications, notif)
    }

    fn alloc_tcb(&mut self, tcb: TcbObject) -> Result<ObjectHandle, &'static str> {
        Self::alloc_object(&mut self.tcbs, tcb)
    }

    fn alloc_frame(&mut self, frame: FrameObject) -> Result<ObjectHandle, &'static str> {
        Self::alloc_object(&mut self.frames, frame)
    }

    pub(crate) fn cnode(&self, id: u64) -> Option<&CNode> {
        Self::get_object(&self.cnodes, id)
    }

    pub(crate) fn frame_owner_cspace_root(&self, id: u64) -> Option<ObjectHandle> {
        Self::get_object(&self.frames, id).map(|frame| frame.owner_cspace_root())
    }

    pub(crate) fn cnode_mut(&mut self, id: u64) -> Option<&mut CNode> {
        Self::get_object_mut(&mut self.cnodes, id)
    }

    fn untyped(&self, id: u64) -> Option<&UntypedMemory> {
        Self::get_object(&self.untypeds, id)
    }

    fn untyped_mut(&mut self, id: u64) -> Option<&mut UntypedMemory> {
        Self::get_object_mut(&mut self.untypeds, id)
    }

    pub(crate) fn untyped_object(&self, id: u64) -> Option<&UntypedMemory> {
        self.untyped(id)
    }

    pub(crate) fn untyped_object_mut(&mut self, id: u64) -> Option<&mut UntypedMemory> {
        self.untyped_mut(id)
    }

    pub(crate) fn notification_mut(&mut self, id: u64) -> Option<&mut Notification> {
        Self::get_object_mut(&mut self.notifications, id)
    }

    pub(crate) fn endpoint_mut(&mut self, id: u64) -> Option<&mut IpcEndpoint> {
        Self::get_object_mut(&mut self.endpoints, id)
    }

    fn tcb_mut(&mut self, id: u64) -> Option<&mut TcbObject> {
        Self::get_object_mut(&mut self.tcbs, id)
    }

    fn frame_mut(&mut self, id: u64) -> Option<&mut FrameObject> {
        Self::get_object_mut(&mut self.frames, id)
    }

    fn alloc_dma_domain(&mut self) -> Result<ObjectHandle, DmaDomainError> {
        // F-10: the domain's broker token carries its OWN registry-slot
        // epoch — so the slot's next generation is computed before the
        // object is constructed (mirrors `alloc_object`, two-phase).
        for (i, slot) in self.dma_domains.iter_mut().enumerate() {
            if slot.object.is_some() || slot.generation == GEN_RETIRED {
                continue;
            }
            let Some(next) = slot.generation.checked_add(1) else {
                slot.generation = GEN_RETIRED;
                continue;
            };
            let domain = DmaDomainObject::new(next as u64)
                .map_err(|_| DmaDomainError::RegistryFull("memory domain id space"))?;
            slot.generation = next;
            slot.parent = ParentRef::None;
            slot.object = Some(domain);
            return Ok(ObjectHandle {
                id: (i + 1) as u64,
                generation: next,
            });
        }
        Err(DmaDomainError::RegistryFull("DmaDomain table"))
    }

    pub(crate) fn dma_domain_object(&self, id: u64) -> Option<&DmaDomainObject> {
        Self::get_object(&self.dma_domains, id)
    }

    pub(crate) fn dma_domain_object_mut(&mut self, id: u64) -> Option<&mut DmaDomainObject> {
        Self::get_object_mut(&mut self.dma_domains, id)
    }

    /// Lane-09 (memory-mm): the generation-exact quota principal for
    /// `root_cnode_id` — the live CSpace root a new edge is charged to.
    /// The generation is read inside this CAP_SPACE hold so it cannot
    /// drift between the caller's liveness proof and the charge.
    fn cdt_principal(&self, root_cnode_id: u64) -> Result<CdtPrincipal, &'static str> {
        let slot = Self::slot(&self.cnodes, root_cnode_id)
            .filter(|s| s.object.is_some())
            .ok_or("CDT quota principal root is dead or recycled")?;
        Ok(principal_key(root_cnode_id, slot.generation))
    }

    fn ensure_root_cdt_node(cap: &mut Capability, owner: CdtPrincipal) -> Result<(), &'static str> {
        if cap.cdt_node != CDT_NODE_NONE {
            return Ok(());
        }
        let (root, generation) = CDT.lock().create_root(owner).map_err(|e| e.as_str())?;
        cap.cdt_node = root;
        cap.cdt_gen = generation;
        Ok(())
    }

    /// R-19-1 (§1.7): the parent edge is checked generation-exact so a
    /// recycled node id can never be used as a new derivation root.
    /// Lane-09: the child edge is charged to `owner`, the holder-side
    /// principal.
    fn derive_cdt_node(
        parent: u32,
        parent_gen: u32,
        owner: CdtPrincipal,
    ) -> Result<(u32, u32), &'static str> {
        let mut cdt = CDT.lock();
        if !cdt.is_valid_at(parent, parent_gen) {
            return Err("source capability has invalid CDT node");
        }
        cdt.derive(parent, owner).map_err(|e| e.as_str())
    }

    /// R-19-1 (§1.4): the current generation of the live object `id`
    /// names in `cap_type`'s registry table, or `None` when the cap type
    /// is not registry-backed, `id` is out of range, or the slot is empty.
    fn registry_live_generation(&self, cap_type: CapType, id: u64) -> Option<u32> {
        fn live<T>(table: &[RegistrySlot<T>], id: u64) -> Option<u32> {
            table
                .get(id.checked_sub(1)? as usize)
                .filter(|s| s.object.is_some())
                .map(|s| s.generation)
        }
        match cap_type.registry_table()? {
            TableId::CNode => live(&self.cnodes, id),
            TableId::Untyped => live(&self.untypeds, id),
            TableId::Endpoint => live(&self.endpoints, id),
            TableId::Notification => live(&self.notifications, id),
            TableId::Tcb => live(&self.tcbs, id),
            TableId::Frame => live(&self.frames, id),
            TableId::Vm => live(&self.vms, id),
            TableId::Vcpu => live(&self.vcpus, id),
            TableId::Gmem => live(&self.gmems, id),
            TableId::DmaDomain => live(&self.dma_domains, id),
        }
    }

    /// R-19-1 (§1.4): true iff `cap` names the live registry instance it
    /// was minted for. Non-registry types require `object_gen == GEN_NONE`.
    fn cap_names_live_object(&self, cap: &Capability) -> bool {
        match cap.cap_type.registry_table() {
            None => cap.object_gen == GEN_NONE,
            Some(TableId::CNode) => Self::slot(&self.cnodes, cap.object_ref)
                .map(|s| s.object.is_some() && s.generation == cap.object_gen)
                .unwrap_or(false),
            Some(TableId::Untyped) => Self::slot(&self.untypeds, cap.object_ref)
                .map(|s| s.object.is_some() && s.generation == cap.object_gen)
                .unwrap_or(false),
            Some(TableId::Endpoint) => Self::slot(&self.endpoints, cap.object_ref)
                .map(|s| s.object.is_some() && s.generation == cap.object_gen)
                .unwrap_or(false),
            Some(TableId::Notification) => Self::slot(&self.notifications, cap.object_ref)
                .map(|s| s.object.is_some() && s.generation == cap.object_gen)
                .unwrap_or(false),
            Some(TableId::Tcb) => Self::slot(&self.tcbs, cap.object_ref)
                .map(|s| s.object.is_some() && s.generation == cap.object_gen)
                .unwrap_or(false),
            Some(TableId::Frame) => Self::slot(&self.frames, cap.object_ref)
                .map(|s| s.object.is_some() && s.generation == cap.object_gen)
                .unwrap_or(false),
            Some(TableId::Vm) => Self::slot(&self.vms, cap.object_ref)
                .map(|s| s.object.is_some() && s.generation == cap.object_gen)
                .unwrap_or(false),
            Some(TableId::Vcpu) => Self::slot(&self.vcpus, cap.object_ref)
                .map(|s| s.object.is_some() && s.generation == cap.object_gen)
                .unwrap_or(false),
            Some(TableId::Gmem) => Self::slot(&self.gmems, cap.object_ref)
                .map(|s| s.object.is_some() && s.generation == cap.object_gen)
                .unwrap_or(false),
            Some(TableId::DmaDomain) => Self::slot(&self.dma_domains, cap.object_ref)
                .map(|s| s.object.is_some() && s.generation == cap.object_gen)
                .unwrap_or(false),
        }
    }

    /// R-19-1 (§1.4): true iff `cap`'s derivation edge is the exact edge it
    /// was minted on. `cdt_node == CDT_NODE_NONE` means the edge is not
    /// allocated yet; `cdt_gen` must then be `GEN_NONE`.
    fn cap_edge_valid(cap: &Capability) -> bool {
        if cap.cdt_node == CDT_NODE_NONE {
            return cap.cdt_gen == GEN_NONE;
        }
        CDT.lock().is_valid_at(cap.cdt_node, cap.cdt_gen)
    }

    /// `cap_edge_valid` for callers already holding `CDT` (avoids
    /// re-locking inside scans).
    fn cap_edge_valid_with(cap: &Capability, cdt: &CapDerivationTree) -> bool {
        if cap.cdt_node == CDT_NODE_NONE {
            return cap.cdt_gen == GEN_NONE;
        }
        cdt.is_valid_at(cap.cdt_node, cap.cdt_gen)
    }

    /// REV-01: use-side liveness for a capability — its `cap_type`
    /// selects the registry table, the slot must hold exactly
    /// `cap.object_gen`, and the cap's own CDT edge must still be valid.
    /// A stale or revoked cap is inert: it resolves NOTHING, never the
    /// recycled occupant of the slot.
    pub(crate) fn cap_usable(&self, cap: &Capability) -> bool {
        self.slot_matches_handle(cap.cap_type, cap.object_handle())
            && Self::cap_edge_valid(cap)
    }

    /// F-L14-1 (lane-14 sec-capiso): every entry point that takes a
    /// `root: &Capability` and then walks `root.object_ref` as a CNode id
    /// must first prove the root is CNode-typed AND live. Registry ids
    /// are allocated per table, so a live cap of another type can carry
    /// an `object_ref` that numerically collides with a foreign CNode id
    /// — without this gate the walk silently trespasses into that CNode
    /// (a function-level type confusion). All syscall callers pass
    /// `current_cspace_root()`, which already enforces the tag; this is
    /// the fail-closed gate should any of these functions ever be driven
    /// by a differently-constructed root.
    fn require_live_cnode_root(&self, root: &Capability) -> Result<(), &'static str> {
        if root.cap_type != CapType::CNode {
            return Err("CSpace root is not a CNode capability");
        }
        if !self.cap_usable(root) {
            return Err("CSpace root is dead or recycled");
        }
        Ok(())
    }

    /// `owner_root_id`: the root CNode of the CSpace tree this insert
    /// lands in — the Lane-09 quota principal charged when the funnel has
    /// to stamp a fresh CDT root edge. Callers pass the root they walked
    /// (their own CSpace); bootstrap passes the new root itself.
    fn insert_cap_slot(
        &mut self,
        cnode_id: u64,
        slot: usize,
        mut cap: Capability,
        owner_root_id: u64,
    ) -> Result<(), &'static str> {
        // R-19-1: a registry-backed cap naming a *live* object must carry
        // that object's current generation — a tripwire for insert paths
        // that forget the stamp. A cap naming an empty slot is inert (it
        // resolves to nothing), so `GEN_NONE` on it is harmless.  Must be
        // computed before borrowing the destination CNode.
        let live_gen = self.registry_live_generation(cap.cap_type, cap.object_ref);

        // Lane-09: when the funnel will have to stamp a fresh root edge
        // (cap carries none), the holder principal must be resolved
        // BEFORE `cnode_mut` borrows the destination — `cdt_principal`
        // reads the CNode registry immutably. Resolved lazily so already-
        // derived caps never re-resolve (or fail on) the principal.
        let edge_owner = if cap.cdt_node == CDT_NODE_NONE {
            Some(self.cdt_principal(owner_root_id)?)
        } else {
            None
        };

        let Some(cnode) = self.cnode_mut(cnode_id) else {
            return Err("invalid CNode object");
        };

        if slot >= cnode.num_slots() {
            return Err("destination slot out of range");
        }

        if cnode.get(slot).is_some() {
            return Err("destination slot already occupied");
        }

        if let Some(live_gen) = live_gen {
            debug_assert!(
                cap.object_gen == live_gen,
                "registry capability inserted with a stale generation stamp"
            );
        }

        // R0.5 policy (`shared/src/r05_vm_policy.rs`): EXECUTE is never a
        // legal right on Vm-family caps — fail closed at the insert funnel.
        // R0.6 A16-D-4: same rule for `DmaDomain`.
        if (cap.cap_type.is_vm_family() || cap.cap_type.is_dma_domain())
            && cap.has_right(CapRights::EXECUTE)
        {
            return Err("EXECUTE is never legal on Vm-family or DmaDomain capabilities");
        }

        // `edge_owner` was resolved (and is `Some`) exactly when the cap
        // still needs a stamped edge; `NO_PRINCIPAL` is unreachable for
        // the `ensure` early-return path.
        Self::ensure_root_cdt_node(
            &mut cap,
            edge_owner.unwrap_or(super::cdt::CDT_NO_PRINCIPAL),
        )?;
        f10_note_inserted_edge(&cap);
        let replaced = cnode.insert(slot, cap);
        debug_assert!(replaced.is_none());
        Ok(())
    }

    fn destination_slot_is_empty(&self, cnode_id: u64, slot: usize) -> Result<(), &'static str> {
        let cnode = self
            .cnode(cnode_id)
            .ok_or("invalid destination CNode object")?;
        if slot >= cnode.num_slots() {
            return Err("destination slot out of range");
        }
        if !cnode.is_empty(slot) {
            return Err("destination slot already occupied");
        }
        Ok(())
    }

    fn cptr_extract(cptr: u64, bit_offset: u8, bit_count: u8) -> Option<u64> {
        if bit_count == 0 {
            return Some(0);
        }
        if bit_count > 64 {
            return None;
        }
        let end = bit_offset.checked_add(bit_count)?;
        if end > 64 {
            return None;
        }

        if bit_count == 64 {
            return (bit_offset == 0).then_some(cptr);
        }

        let mask = (1u64 << bit_count) - 1;
        Some((cptr >> bit_offset) & mask)
    }

    fn cptr_has_remaining_bits(cptr: u64, bit_offset: u8) -> bool {
        if bit_offset >= 64 {
            return false;
        }
        (cptr >> bit_offset) != 0
    }

    pub(crate) fn lookup_slot_cap(&self, root_cnode_id: u64, cptr: u64) -> Option<Capability> {
        let mut cnode_id = root_cnode_id;
        let mut bit_offset = 0u8;

        for _ in 0..MAX_CSPACE_WALK_DEPTH {
            let cnode = match self.cnode(cnode_id) {
                Some(c) => c,
                None => {
                    crate::serial_println!(
                        "[DEBUG] lookup_slot_cap: cnode_id={} does not exist",
                        cnode_id
                    );
                    return None;
                }
            };

            let guard = match Self::cptr_extract(cptr, bit_offset, cnode.guard_bits()) {
                Some(g) => g,
                None => {
                    crate::serial_println!(
                        "[DEBUG] lookup_slot_cap: cptr_extract for guard failed. bit_offset={}, cnode.guard_bits()={}",
                        bit_offset,
                        cnode.guard_bits()
                    );
                    return None;
                }
            };
            if guard != cnode.guard() {
                crate::serial_println!(
                    "[DEBUG] lookup_slot_cap: guard mismatch. Expected {}, got {}",
                    cnode.guard(),
                    guard
                );
                return None;
            }
            bit_offset = bit_offset.checked_add(cnode.guard_bits())?;

            let slot_val = match Self::cptr_extract(cptr, bit_offset, cnode.radix_bits()) {
                Some(v) => v,
                None => {
                    crate::serial_println!("[DEBUG] lookup_slot_cap: cptr_extract for slot failed");
                    return None;
                }
            };
            let slot = match usize::try_from(slot_val) {
                Ok(s) => s,
                Err(_) => {
                    crate::serial_println!(
                        "[DEBUG] lookup_slot_cap: slot value {} is not valid usize",
                        slot_val
                    );
                    return None;
                }
            };
            bit_offset = bit_offset.checked_add(cnode.radix_bits())?;

            let cap = match cnode.get(slot) {
                Some(c) => c.clone(),
                None => {
                    return None;
                }
            };
            // R-19-1 (§1.4): a cap whose object instance is gone or whose
            // derivation edge is revoked/recycled resolves exactly as if the
            // slot were empty. This keeps the public error surface unchanged
            // (the caller sees "no capability", never "stale capability").
            if !self.cap_names_live_object(&cap) || !Self::cap_edge_valid(&cap) {
                return None;
            }
            if cap.cap_type != CapType::CNode || !Self::cptr_has_remaining_bits(cptr, bit_offset) {
                return Some(cap);
            }

            cnode_id = cap.object_ref;
        }
        crate::serial_println!("[DEBUG] lookup_slot_cap: MAX_CSPACE_WALK_DEPTH exceeded");
        None
    }

    /// Resolve sender CPtrs for IPC without mutating CSpace or CDT state.
    /// REV-01: `root` is the retained sender root `Capability` — the walk
    /// begins only for the exact live instance (generation + edge).
    pub(crate) fn resolve_ipc_send_caps(
        &self,
        root: &Capability,
        cptrs: &[u64],
    ) -> Result<[Option<Capability>; 3], &'static str> {
        if cptrs.len() > 3 {
            return Err("too many extra caps (max 3)");
        }
        // F-L14-1: the send-side root must be a live CNode cap — a live
        // cap of another type can collide numerically with a foreign
        // CNode id and would otherwise walk it (see
        // `require_live_cnode_root`).
        self.require_live_cnode_root(root)?;
        let mut caps = [None, None, None];
        for (index, cptr) in cptrs.iter().copied().enumerate() {
            let cap = self
                .lookup_slot_cap(root.object_ref, cptr)
                .ok_or("invalid cap CPtr in IPC send")?;
            if cap.cap_type == CapType::Null {
                return Err("null capability in IPC cap transfer");
            }
            if !cap.has_right(CapRights::GRANT) {
                return Err("capability missing GRANT right for IPC transfer");
            }
            caps[index] = Some(cap);
        }
        Ok(caps)
    }

    fn validate_retype_request(
        object_type: CapType,
        object_size_bits: u8,
        count: usize,
    ) -> Result<(), &'static str> {
        match object_type {
            CapType::Endpoint => {
                if count != 1 {
                    return Err("endpoint retype supports count=1 only");
                }
                if object_size_bits != ENDPOINT_OBJECT_SIZE_BITS {
                    return Err("endpoint retype expects size_bits=6");
                }
                Ok(())
            }
            CapType::Notification => {
                if count != 1 {
                    return Err("notification retype supports count=1 only");
                }
                if object_size_bits != NOTIFICATION_OBJECT_SIZE_BITS {
                    return Err("notification retype expects size_bits=6");
                }
                Ok(())
            }
            CapType::CNode => {
                if count != 1 {
                    return Err("CNode retype supports count=1 only");
                }
                if !(MIN_CNODE_RADIX_BITS..=MAX_CNODE_RADIX_BITS).contains(&object_size_bits) {
                    return Err("CNode retype expects size_bits in [4..12]");
                }
                Ok(())
            }
            CapType::Tcb => {
                if count != 1 {
                    return Err("TCB retype supports count=1 only");
                }
                if object_size_bits != TCB_OBJECT_SIZE_BITS {
                    return Err("TCB retype expects size_bits=11");
                }
                Ok(())
            }
            CapType::Frame => {
                if count != 1 {
                    return Err("Frame retype supports count=1 only");
                }
                if object_size_bits != FRAME_OBJECT_SIZE_BITS_4K {
                    return Err("Frame retype expects size_bits=12");
                }
                Ok(())
            }
            CapType::IoMem => {
                if count != 1 {
                    return Err("IoMem retype supports count=1 only");
                }
                if object_size_bits != FRAME_OBJECT_SIZE_BITS_4K {
                    return Err("IoMem retype expects size_bits=12");
                }
                Ok(())
            }
            _ => Err("object type not supported by SYS_RETYPE"),
        }
    }

    fn create_root_cspace(
        &mut self,
        profile: RootCspaceProfile,
    ) -> Result<Capability, &'static str> {
        // LANE-09 round-2 feasibility preflight (pmm.rs "order>0
        // contract"): a Minimal root consumes ONE order-10 block, a
        // SystemManager root eleven (bootstrap + frame + spawn +
        // agent-mem x6 + agent-image x2).
        // `allocatable_count(BOOTSTRAP_UNTYPED_ORDER)`
        // is EXACT for this homogeneous demand — order 10 is the buddy
        // maximum, so every grant must come from a whole order-10 free
        // block — where `largest_free_order()` could only prove >= 1
        // exists. Refusing HERE leaves zero registry and zero PMM state.
        // The count can go stale under a racing split (another core's
        // order-0 alloc carving an order-10 block downward), so the fill
        // body keeps its per-arm typed refusals, now backstopped by a
        // `destroy_cspace` of the partial root.
        let untyped_blocks_needed: usize = match profile {
            RootCspaceProfile::Minimal => 1,
            RootCspaceProfile::SystemManager => {
                3 + veridian_shared::syscall_abi::AGENT_MEM_UNTYPED_SLOTS.len()
                    + veridian_shared::syscall_abi::AGENT_IMAGE_UNTYPED_SLOTS.len()
            }
        };
        {
            let pmm = crate::mm::pmm::PMM.lock();
            let allocatable = pmm.allocatable_count(BOOTSTRAP_UNTYPED_ORDER);
            if allocatable < untyped_blocks_needed {
                crate::serial_println!(
                    "[CAP] root cspace refused: {} order-{} blocks allocatable, {} needed (fragmented pool)",
                    allocatable,
                    BOOTSTRAP_UNTYPED_ORDER,
                    untyped_blocks_needed
                );
                return Err("insufficient contiguous memory for root cspace");
            }
        }

        let root_cnode = CNode::new(ROOT_CNODE_RADIX_BITS, 0, 0)
            .ok_or("failed to create root CNode (slots pool full)")?;
        let root_handle = self.alloc_cnode(root_cnode)?;
        let root_cnode_id = root_handle.id;
        let root_cap = Capability::for_object(CapType::CNode, CapRights::ALL, root_handle);

        // Lane-09 (memory-mm): stamp the SystemManager's elevated CDT
        // quota BEFORE its first charge — the self-cap insert below is
        // the first edge the new root is billed for. The ADR-0005 grant
        // model banks every agent-provisioned frame edge inside init's
        // own CSpace, so the standard 1/4-pool share would kill spawn.
        if profile == RootCspaceProfile::SystemManager {
            CDT.lock().set_principal_limit(
                principal_key(root_handle.id, root_handle.generation),
                super::cdt::CDT_QUOTA_BOOTSTRAP,
            );
        }

        // LANE-09 r2: everything below mutates the fresh root or the PMM,
        // so the fill runs as its own helper — a mid-build refusal (the
        // pre-check gone stale, a full object table) tears the partial
        // root down through the ordinary destroy path, returning every
        // registered PmmOwned untyped to the PMM instead of orphaning it
        // behind a root no caller ever saw. `destroy_cspace` runs
        // zero-mutation preflights before freeing, so a refused teardown
        // leaves the residue exactly where the pre-r2 code left it —
        // bounded, and now logged.
        if let Err(err) = self.create_root_cspace_fill(profile, root_cnode_id, &root_cap) {
            match self.destroy_cspace(root_cnode_id) {
                Ok(_) => crate::serial_println!(
                    "[CAP] root cspace mid-build refusal '{}' — partial root reclaimed",
                    err
                ),
                Err(teardown) => crate::serial_println!(
                    "[CAP] root cspace mid-build refusal '{}' — teardown refused: {} (bounded leak)",
                    err,
                    teardown
                ),
            }
            return Err(err);
        }
        Ok(root_cap)
    }

    /// Body of [`create_root_cspace`]: every step that mutates the fresh
    /// root. On `Err` the caller reclaims the partial root via
    /// `destroy_cspace`; each PMM grant therefore frees its own block if
    /// the untyped registry refuses it, so no order-10 block can strand
    /// unregistered in the gap between `allocate` and `alloc_untyped`.
    fn create_root_cspace_fill(
        &mut self,
        profile: RootCspaceProfile,
        root_cnode_id: u64,
        root_cap: &Capability,
    ) -> Result<(), &'static str> {
        self.insert_cap_slot(root_cnode_id, ROOT_SELF_SLOT, root_cap.clone(), root_cnode_id)?;

        let ut_base = crate::mm::pmm::PMM
            .lock()
            .allocate(BOOTSTRAP_UNTYPED_ORDER)
            .ok_or("failed to allocate bootstrap untyped memory")?;
        let ut_size_bits = (12 + BOOTSTRAP_UNTYPED_ORDER) as u8;
        let ut_handle = match self.alloc_untyped(UntypedMemory::new_owned(
            ut_base,
            ut_size_bits,
            BOOTSTRAP_UNTYPED_ORDER as u8,
        )) {
            Ok(handle) => handle,
            Err(err) => {
                let _ = crate::mm::pmm::PMM
                    .lock()
                    .free(ut_base, BOOTSTRAP_UNTYPED_ORDER);
                return Err(err);
            }
        };
        let ut_cap = Capability::for_object(CapType::Untyped, CapRights::ALL, ut_handle);
        self.insert_cap_slot(root_cnode_id, ROOT_UNTYPED_SLOT, ut_cap, root_cnode_id)?;

        // ADR-0005: Minimal roots stop here — authority beyond the self
        // CNode and one bootstrap Untyped must arrive by explicit grant.
        if profile == RootCspaceProfile::Minimal {
            return Ok(());
        }

        // Dedicated RAM Untyped for transient frame-heavy validation paths.
        // This keeps the generic bootstrap Untyped available for endpoints,
        // CNodes, TCBs, and loader-owned objects without requiring a PMM block
        // larger than the current 4 MiB buddy maximum.
        let frame_ut_base = crate::mm::pmm::PMM
            .lock()
            .allocate(FRAME_UNTYPED_ORDER)
            .ok_or("failed to allocate frame untyped memory")?;
        let frame_ut_size_bits = (12 + FRAME_UNTYPED_ORDER) as u8;
        let frame_ut_handle = match self.alloc_untyped(UntypedMemory::new_owned(
            frame_ut_base,
            frame_ut_size_bits,
            FRAME_UNTYPED_ORDER as u8,
        )) {
            Ok(handle) => handle,
            Err(err) => {
                let _ = crate::mm::pmm::PMM
                    .lock()
                    .free(frame_ut_base, FRAME_UNTYPED_ORDER);
                return Err(err);
            }
        };
        let frame_ut_cap =
            Capability::for_object(CapType::Untyped, CapRights::ALL, frame_ut_handle);
        self.insert_cap_slot(
            root_cnode_id,
            ROOT_FRAME_UNTYPED_SLOT,
            frame_ut_cap,
            root_cnode_id,
        )?;

        // LANE-09 spawn-pool cycle model: a second PMM-sourced untyped
        // dedicated to `spawn_component`'s mortal objects (child CNode,
        // endpoint, scratch frame, banked pages). Unlike slot 23 it is
        // reset-capable: once every carved child is reaped,
        // `SYS_UNTYPED_RESET` zeroes the watermark and the next spawn
        // cycle gets a fresh pool — `reap-freed=0` becomes
        // cycle-freed=pool on empty. Row TCBs deliberately stay on the
        // frame pool: TCB objects are scheduler-pinned forever, so a
        // TCB stamped with this pool's parentage would pin the reset
        // check permanently (their charge is bounded by row count, not
        // cycle count — see slot_layout.rs).
        let spawn_ut_base = crate::mm::pmm::PMM
            .lock()
            .allocate(FRAME_UNTYPED_ORDER)
            .ok_or("failed to allocate spawn-pool untyped")?;
        let spawn_ut_size_bits = (12 + FRAME_UNTYPED_ORDER) as u8;
        let spawn_ut_handle = match self.alloc_untyped(UntypedMemory::new_owned(
            spawn_ut_base,
            spawn_ut_size_bits,
            FRAME_UNTYPED_ORDER as u8,
        )) {
            Ok(handle) => handle,
            Err(err) => {
                let _ = crate::mm::pmm::PMM
                    .lock()
                    .free(spawn_ut_base, FRAME_UNTYPED_ORDER);
                return Err(err);
            }
        };
        let spawn_ut_cap =
            Capability::for_object(CapType::Untyped, CapRights::ALL, spawn_ut_handle);
        self.insert_cap_slot(
            root_cnode_id,
            ROOT_SPAWN_UNTYPED_SLOT,
            spawn_ut_cap,
            root_cnode_id,
        )?;

        // ADR-0005 memory-grant pool: six buddy-safe 4 MiB untypeds the
        // loader uses to pre-provision child heaps and worker stacks, so
        // children never need the uncapped anon-mapping concession.
        for &slot in veridian_shared::syscall_abi::AGENT_MEM_UNTYPED_SLOTS.iter() {
            let base = crate::mm::pmm::PMM
                .lock()
                .allocate(FRAME_UNTYPED_ORDER)
                .ok_or("failed to allocate agent-memory untyped")?;
            let handle = match self.alloc_untyped(UntypedMemory::new_owned(
                base,
                frame_ut_size_bits,
                FRAME_UNTYPED_ORDER as u8,
            )) {
                Ok(handle) => handle,
                Err(err) => {
                    let _ = crate::mm::pmm::PMM.lock().free(base, FRAME_UNTYPED_ORDER);
                    return Err(err);
                }
            };
            let cap = Capability::for_object(CapType::Untyped, CapRights::ALL, handle);
            self.insert_cap_slot(root_cnode_id, slot as usize, cap, root_cnode_id)?;
        }

        // ADR-0005 loader-image pool: two buddy-safe 4 MiB untypeds the
        // loader carves agent ELF images, main stacks, scratch frames, and
        // the safetensors mapping from. Splitting image pages off the
        // bootstrap untyped keeps that region for small kernel objects
        // (endpoints/TCBs/CNodes); the three default-profile agent images
        // alone would otherwise exhaust it mid-spawn.
        for &slot in veridian_shared::syscall_abi::AGENT_IMAGE_UNTYPED_SLOTS.iter() {
            let base = crate::mm::pmm::PMM
                .lock()
                .allocate(FRAME_UNTYPED_ORDER)
                .ok_or("failed to allocate agent-image untyped")?;
            let handle = match self.alloc_untyped(UntypedMemory::new_owned(
                base,
                frame_ut_size_bits,
                FRAME_UNTYPED_ORDER as u8,
            )) {
                Ok(handle) => handle,
                Err(err) => {
                    let _ = crate::mm::pmm::PMM.lock().free(base, FRAME_UNTYPED_ORDER);
                    return Err(err);
                }
            };
            let cap = Capability::for_object(CapType::Untyped, CapRights::ALL, handle);
            self.insert_cap_slot(root_cnode_id, slot as usize, cap, root_cnode_id)?;
        }

        // Insert global IoPort capability (allows ports 0..65535)
        let ioport_cap = Capability::new(CapType::IoPort, CapRights::ALL, 0xFFFF0000u64);
        self.insert_cap_slot(root_cnode_id, ROOT_IOPORT_SLOT, ioport_cap, root_cnode_id)?;

        // Insert global Interrupt capability (allows IRQs 0..255)
        let interrupt_cap = Capability::new(CapType::Interrupt, CapRights::ALL, 0xFF0000u64);
        self.insert_cap_slot(root_cnode_id, ROOT_INTERRUPT_SLOT, interrupt_cap, root_cnode_id)?;

        // Insert global Policy manager capability
        let policy_cap = Capability::new(CapType::Policy, CapRights::ALL, 0);
        self.insert_cap_slot(root_cnode_id, ROOT_POLICY_SLOT, policy_cap, root_cnode_id)?;

        // Expose a Reserved/MMIO physical region as Untyped at slot 20
        let mut found_reserved = false;
        let boot_info = unsafe { crate::BOOT_INFO };
        if let Some(info) = boot_info {
            let regions = info.memory_map.regions();
            for region in regions {
                if region.kind != veridian_shared::boot_info::MemoryRegionKind::Usable {
                    let base = region.start;
                    let size_bits = 12; // 4 KiB
                    if let Ok(ut_handle) = self.alloc_untyped(UntypedMemory::new_foreign(
                        crate::mm::address::PhysAddr::new(base),
                        size_bits,
                    )) {
                        let ut_cap =
                            Capability::for_object(CapType::Untyped, CapRights::ALL, ut_handle);
                        if self
                            .insert_cap_slot(
                                root_cnode_id,
                                veridian_shared::slot_layout::BOOTSTRAP_ROOT_MMIO_RESERVED_SLOT
                                    as usize,
                                ut_cap,
                                root_cnode_id,
                            )
                            .is_ok()
                        {
                            crate::serial_println!(
                                "[CAP] Created MMIO/Reserved Untyped at slot 20 for phys {0:#x}",
                                base
                            );
                            found_reserved = true;
                            break;
                        }
                    }
                }
            }
        }
        if !found_reserved {
            let base = 0xFEC00000u64;
            let size_bits = 12;
            let ut_handle = self.alloc_untyped(UntypedMemory::new_foreign(
                crate::mm::address::PhysAddr::new(base),
                size_bits,
            ))?;
            let ut_cap = Capability::for_object(CapType::Untyped, CapRights::ALL, ut_handle);
            self.insert_cap_slot(
                root_cnode_id,
                veridian_shared::slot_layout::BOOTSTRAP_ROOT_MMIO_RESERVED_SLOT as usize,
                ut_cap,
                root_cnode_id,
            )?;
            crate::serial_println!(
                "[CAP] Created fallback MMIO/Reserved Untyped at slot 20 for phys {0:#x}",
                base
            );
        }

        // Expose the UEFI Framebuffer as Untyped at slot 21
        if let Some(info) = boot_info {
            if let Some(fb_info) = info.framebuffer {
                let base = fb_info.address;
                let size = fb_info.size;
                let size_bits = (size.next_power_of_two().trailing_zeros()) as u8;
                if let Ok(ut_handle) = self.alloc_untyped(UntypedMemory::new_foreign(
                    crate::mm::address::PhysAddr::new(base),
                    size_bits,
                )) {
                    let ut_cap =
                        Capability::for_object(CapType::Untyped, CapRights::ALL, ut_handle);
                    if self
                        .insert_cap_slot(root_cnode_id, 21, ut_cap, root_cnode_id)
                        .is_ok()
                    {
                        crate::serial_println!(
                            "[CAP] Created Framebuffer Untyped at slot 21 for phys {0:#x} (size_bits={1})",
                            base,
                            size_bits
                        );
                    }
                }
            }
        }

        Ok(())
    }

    pub(crate) fn retype_into_slot(
        &mut self,
        root_cnode_id: u64,
        source_untyped_id: u64,
        source_rights: CapRights,
        dest_cptr: u64,
        object_type: CapType,
        object_size_bits: u8,
        count: usize,
    ) -> Result<Capability, &'static str> {
        let dest_slot = usize::try_from(dest_cptr).map_err(|_| "invalid destination cptr")?;
        {
            let Some(cnode) = self.cnode(root_cnode_id) else {
                return Err("invalid CNode object");
            };
            if dest_slot >= cnode.num_slots() {
                return Err("destination slot out of range");
            }
            if cnode.get(dest_slot).is_some() {
                return Err("destination slot already occupied");
            }
        }

        Self::validate_retype_request(object_type, object_size_bits, count)?;

        let target_phys = {
            let Some(untyped) = self.untyped(source_untyped_id) else {
                return Err("invalid Untyped object");
            };
            let object_size = 1u64 << object_size_bits;
            let aligned_watermark = (untyped.watermark + object_size - 1) & !(object_size - 1);
            untyped.base.as_u64() + aligned_watermark
        };
        let total_size = (1u64 << object_size_bits)
            .checked_mul(count as u64)
            .ok_or("retype size overflow")?;

        let in_usable = is_address_in_usable_ram(target_phys, total_size);
        if object_type == CapType::IoMem {
            if in_usable {
                return Err("Usable RAM cannot be retyped to IoMem");
            }
        } else {
            if !in_usable {
                return Err("Non-RAM/Reserved memory can only be retyped to normal kernel objects");
            }
        }

        // LANE-09 (spawn OOM/exhaustion audit): the watermark captured
        // here is the rollback point — `untyped.retype` below advances it
        // BEFORE the registry object exists, so every later failure must
        // restore it or the carved region is charged to the untyped with
        // no object ever owning it. Untyped memory only returns on a
        // whole-untyped revoke, so a registry-full retry loop would
        // otherwise convert a recoverable condition into permanent pool
        // exhaustion (count*object_size lost per failed call).
        let prior_watermark = self
            .untyped(source_untyped_id)
            .map(|untyped| untyped.watermark)
            .unwrap_or(0);

        let retyped = {
            let Some(untyped) = self.untyped_mut(source_untyped_id) else {
                crate::serial_println!("[CAP] retype_into_slot: invalid Untyped object");
                return Err("invalid Untyped object");
            };
            match untyped.retype(object_type, object_size_bits, count) {
                Ok(result) => result,
                Err(err) => {
                    crate::serial_println!(
                        "[CAP] retype_into_slot: untyped failure source={} dest_slot={} requested_type={:?} size_bits={} count={} base={:#x} watermark={} size={} free={} error={}",
                        source_untyped_id,
                        dest_slot,
                        object_type,
                        object_size_bits,
                        count,
                        untyped.base.as_u64(),
                        untyped.watermark,
                        untyped.size(),
                        untyped.free_space(),
                        err,
                    );
                    return Err("untyped retype failed");
                }
            }
        };

        // R-19-2: record the exact parentage (untyped index + slot generation)
        // on the newly allocated child slot.
        let source_gen = self.untypeds[(source_untyped_id - 1) as usize].generation;
        let parent_ref = ParentRef::Untyped {
            index: source_untyped_id as u16,
            generation: source_gen,
        };

        // A-19-4 (§3.8): the first cap of a carved object never exceeds the
        // authority of the source Untyped cap — READ/WRITE/GRANT intersect,
        // REVOKE is always granted, EXECUTE comes from the family mask.
        let created_rights = created_cap_rights(object_type, source_rights);

        // LANE-09 (spawn OOM/exhaustion audit): the carve above already
        // advanced the untyped watermark. A registry alloc failure below
        // leaves NO object owning the carved region — restore the
        // watermark so a registry-full retry does not permanently burn
        // untyped bytes. Closure form keeps the `?` arms intact while
        // funneling every alloc error through one unwind point.
        let alloc_result: Result<Capability, &'static str> = (|| {
            Ok(match object_type {
                CapType::Endpoint => {
                    let handle = self.alloc_endpoint(IpcEndpoint::new())?;
                    self.endpoints[(handle.id - 1) as usize].parent = parent_ref;
                    Capability::for_object(CapType::Endpoint, created_rights, handle)
                }
                CapType::Notification => {
                    let handle = self.alloc_notification(Notification::new())?;
                    self.notifications[(handle.id - 1) as usize].parent = parent_ref;
                    Capability::for_object(CapType::Notification, created_rights, handle)
                }
                CapType::CNode => {
                    let cnode = CNode::new(object_size_bits, 0, 0)
                        .ok_or("failed to create CNode (slots pool full)")?;
                    let handle = self.alloc_cnode(cnode)?;
                    self.cnodes[(handle.id - 1) as usize].parent = parent_ref;
                    Capability::for_object(CapType::CNode, created_rights, handle)
                }
                CapType::Tcb => {
                    let handle = self.alloc_tcb(TcbObject {
                        _phys_base: retyped.phys_base,
                        _size_bits: object_size_bits,
                        priority: 128,
                        bound_thread_idx: None,
                        bound_thread_gen: 0,
                    })?;
                    self.tcbs[(handle.id - 1) as usize].parent = parent_ref;
                    Capability::for_object(CapType::Tcb, created_rights, handle)
                }
                CapType::Frame => {
                    let handle = self.alloc_frame(FrameObject {
                        phys_base: retyped.phys_base,
                        size_bits: object_size_bits,
                        // L13-6: generation-exact owner stamp — a recycled
                        // root id cannot alias this object into the newer
                        // occupant's epoch at the share gates.
                        owner_cspace_root: self.cspace_root_stamp(root_cnode_id),
                        mappings: [None; MAX_MAPPINGS],
                        dma_ref_count: 0,
                        pmm_order: None,
                    })?;
                    self.frames[(handle.id - 1) as usize].parent = parent_ref;
                    Capability::for_object(CapType::Frame, created_rights, handle)
                }
                CapType::IoMem => {
                    let handle = self.alloc_frame(FrameObject {
                        phys_base: retyped.phys_base,
                        size_bits: object_size_bits,
                        // L13-6: generation-exact owner stamp — a recycled
                        // root id cannot alias this object into the newer
                        // occupant's epoch at the share gates.
                        owner_cspace_root: self.cspace_root_stamp(root_cnode_id),
                        mappings: [None; MAX_MAPPINGS],
                        dma_ref_count: 0,
                        pmm_order: None,
                    })?;
                    self.frames[(handle.id - 1) as usize].parent = parent_ref;
                    Capability::for_object(CapType::IoMem, created_rights, handle)
                }
                _ => unreachable!("validated by validate_retype_request"),
            })
        })();

        let new_cap = match alloc_result {
            Ok(cap) => cap,
            Err(err) => {
                // No registry object exists for the carve — hand the
                // region back to the untyped so the failure is clean and
                // the retry sees the same headroom it started with.
                if let Some(untyped) = self.untyped_mut(source_untyped_id) {
                    untyped.watermark = prior_watermark;
                }
                return Err(err);
            }
        };

        if let Err(err) =
            self.insert_cap_slot(root_cnode_id, dest_slot, new_cap.clone(), root_cnode_id)
        {
            // The object exists but was never installed: drop it through
            // the same orphan helper the reclaim pass uses, THEN restore
            // the watermark — but only when the drop actually happened.
            // A TCB is scheduler-pinned (`free_orphan` returns false): it
            // still names the carved range, so the watermark must stay
            // consumed or a later retype could re-issue the same range to
            // a second owner (capability aliasing). That residual is
            // bounded and consistent with monotonic-untyped semantics.
            let mut report = DestroyCspaceReport::empty();
            let freed = self.free_orphan(object_type, new_cap.object_handle(), &mut report);
            if freed {
                if let Some(untyped) = self.untyped_mut(source_untyped_id) {
                    untyped.watermark = prior_watermark;
                }
            }
            return Err(err);
        }
        Ok(new_cap)
    }

    /// G-3 (lane-14 sec-capiso): `source` is the caller-resolved Untyped
    /// capability. Its identity is revalidated inside THIS hold —
    /// generation-exact slot identity plus a valid derivation edge — before
    /// any carve. A bare `object_ref` (the `pub(crate)` kernel-internal
    /// path below) can alias a registry slot recycled between the
    /// syscall's lookup hold and this one: a revoke frees the untyped and
    /// a subsequent alloc can reoccupy the same index over a different
    /// physical range, so the carve would land inside a foreign untyped
    /// the caller never held. Order follows the lane pattern: type tag
    /// first, then rights, then liveness.
    pub(crate) fn retype_cap_into_slot(
        &mut self,
        root_cnode_id: u64,
        source: &Capability,
        dest_cptr: u64,
        object_type: CapType,
        object_size_bits: u8,
        count: usize,
    ) -> Result<Capability, &'static str> {
        if source.cap_type != CapType::Untyped {
            return Err("source capability is not an Untyped");
        }
        if !source.has_right(CapRights::WRITE) {
            return Err("source untyped capability missing WRITE right");
        }
        if !self.cap_usable(source) {
            return Err("source untyped capability is dead or recycled");
        }
        self.retype_into_slot(
            root_cnode_id,
            source.object_ref,
            source.rights,
            dest_cptr,
            object_type,
            object_size_bits,
            count,
        )
    }

    fn resolve_dest_cnode(
        &self,
        root_cnode_id: u64,
        dest_cnode_cptr: u64,
    ) -> Result<Capability, &'static str> {
        let dest_cnode_cap = self
            .lookup_slot_cap(root_cnode_id, dest_cnode_cptr)
            .ok_or("invalid destination CNode capability pointer")?;
        if dest_cnode_cap.cap_type != CapType::CNode {
            return Err("destination capability is not a CNode");
        }
        if !destination_cnode_allows_insert(&dest_cnode_cap) {
            return Err("destination CNode capability missing WRITE right");
        }
        Ok(dest_cnode_cap)
    }

    fn resolve_source_grantable(
        &self,
        root_cnode_id: u64,
        source_cptr: u64,
    ) -> Result<Capability, &'static str> {
        let source_cap = self
            .lookup_slot_cap(root_cnode_id, source_cptr)
            .ok_or("invalid source capability pointer")?;
        if source_cap.cap_type == CapType::Null {
            return Err("source capability is null");
        }
        if !source_cap.has_right(CapRights::GRANT) {
            return Err("source capability missing GRANT right");
        }
        if source_cap.cdt_node == CDT_NODE_NONE {
            return Err("source capability missing CDT node");
        }
        Ok(source_cap)
    }

    fn copy_cap_to_cnode_slot(
        &mut self,
        root_cnode_id: u64,
        source_cptr: u64,
        dest_cnode_cptr: u64,
        dest_slot: usize,
    ) -> Result<(), &'static str> {
        let source_cap = self.resolve_source_grantable(root_cnode_id, source_cptr)?;
        let dest_cnode_cap = self.resolve_dest_cnode(root_cnode_id, dest_cnode_cptr)?;
        self.destination_slot_is_empty(dest_cnode_cap.object_ref, dest_slot)?;

        let mut child = source_cap
            .mint(source_cap.rights, source_cap.badge)
            .ok_or("failed to mint derived capability")?;
        let owner = self.cdt_principal(root_cnode_id)?;
        let (cdt_node, cdt_gen) =
            Self::derive_cdt_node(source_cap.cdt_node, source_cap.cdt_gen, owner)?;
        child.cdt_node = cdt_node;
        child.cdt_gen = cdt_gen;

        self.insert_cap_slot(dest_cnode_cap.object_ref, dest_slot, child, root_cnode_id)
    }

    pub(crate) fn mint_cap_to_cnode_slot(
        &mut self,
        root_cnode_id: u64,
        source_cptr: u64,
        dest_cnode_cptr: u64,
        dest_slot: usize,
        new_rights: CapRights,
        badge: u64,
    ) -> Result<(), &'static str> {
        let source_cap = self.resolve_source_grantable(root_cnode_id, source_cptr)?;
        let dest_cnode_cap = self.resolve_dest_cnode(root_cnode_id, dest_cnode_cptr)?;
        self.destination_slot_is_empty(dest_cnode_cap.object_ref, dest_slot)?;

        let mut child = source_cap
            .mint(new_rights, badge)
            .ok_or("failed to mint derived capability")?;
        let owner = self.cdt_principal(root_cnode_id)?;
        let (cdt_node, cdt_gen) =
            Self::derive_cdt_node(source_cap.cdt_node, source_cap.cdt_gen, owner)?;
        child.cdt_node = cdt_node;
        child.cdt_gen = cdt_gen;

        self.insert_cap_slot(dest_cnode_cap.object_ref, dest_slot, child, root_cnode_id)
    }

    /// Broker-mediated VirtIO capability delivery (Phase 4 G3): constructs the
    /// capability through the broker handoff table (mint-once, authorization
    /// enforced there) and installs it at `(dest_cnode, slot)` through the
    /// `insert_cap_slot` funnel — REV-10: the funnel stamps a CDT root edge,
    /// so the installed cap participates in Phase-A revoke.
    #[cfg(any(feature = "virtio", test))]
    pub fn bind_virtio_to_cnode_slot(
        &mut self,
        root_cnode_id: u64,
        dest_cnode_cptr: u64,
        dest_slot: usize,
        device_handle: u64,
        rights: CapRights,
    ) -> Result<(), &'static str> {
        let dest_cnode_cap = self.resolve_dest_cnode(root_cnode_id, dest_cnode_cptr)?;
        self.destination_slot_is_empty(dest_cnode_cap.object_ref, dest_slot)?;
        let cap = crate::virtio::handoff::mint_device_capability(device_handle, rights)
            .map_err(|_| "broker handoff rejected capability bind")?;
        self.insert_cap_slot(dest_cnode_cap.object_ref, dest_slot, cap, root_cnode_id)?;
        // L13-4: claim latch + owner tag atomically inside this CAP_SPACE
        // hold — the installed cap and the attributed entry can never
        // disagree about which CSpace owns the device.
        // L13-6: the tag is the generation-exact root handle, so the
        // sweep cannot defer to a recycled occupant of the same slot.
        crate::virtio::handoff::mark_handed_off(
            device_handle,
            self.cspace_root_stamp(root_cnode_id),
        );
        Ok(())
    }

    // ─── R0.5 Vm-family object model (Phase 14 / A1) ──────────────────

    fn alloc_vm(&mut self, vm: VmObject) -> Result<ObjectHandle, VmmError> {
        Self::alloc_object(&mut self.vms, vm).map_err(|_| VmmError::RegistryFull("vm table"))
    }

    fn alloc_vcpu(&mut self, vcpu: VcpuObject) -> Result<ObjectHandle, VmmError> {
        Self::alloc_object(&mut self.vcpus, vcpu).map_err(|_| VmmError::RegistryFull("vcpu table"))
    }

    fn alloc_gmem(&mut self, gmem: GuestMemoryObject) -> Result<ObjectHandle, VmmError> {
        Self::alloc_object(&mut self.gmems, gmem).map_err(|_| VmmError::RegistryFull("gmem table"))
    }

    pub(crate) fn vm_object(&self, id: u64) -> Option<&VmObject> {
        Self::get_object(&self.vms, id)
    }

    pub(crate) fn vm_object_mut(&mut self, id: u64) -> Option<&mut VmObject> {
        Self::get_object_mut(&mut self.vms, id)
    }

    #[allow(dead_code)] // consumed by the 14.3 run/pause and 14.4 teardown paths
    pub(crate) fn vcpu_object(&self, id: u64) -> Option<&VcpuObject> {
        Self::get_object(&self.vcpus, id)
    }

    #[allow(dead_code)] // consumed by the 14.3 run/pause and 14.4 teardown paths
    pub(crate) fn vcpu_object_mut(&mut self, id: u64) -> Option<&mut VcpuObject> {
        Self::get_object_mut(&mut self.vcpus, id)
    }

    pub(crate) fn gmem_object(&self, id: u64) -> Option<&GuestMemoryObject> {
        Self::get_object(&self.gmems, id)
    }

    pub(crate) fn gmem_object_mut(&mut self, id: u64) -> Option<&mut GuestMemoryObject> {
        Self::get_object_mut(&mut self.gmems, id)
    }

    pub(crate) fn frame_object(&self, id: u64) -> Option<&FrameObject> {
        Self::get_object(&self.frames, id)
    }

    pub(crate) fn frame_object_mut(&mut self, id: u64) -> Option<&mut FrameObject> {
        Self::get_object_mut(&mut self.frames, id)
    }

    /// §9.4/§9.8.5: every Vm-family op revalidates the resolved cap's CDT
    /// node at entry — `lookup_slot_cap` does not check validity.
    fn require_valid_cdt(cap: &Capability) -> Result<(), VmmError> {
        if cap.cdt_node == CDT_NODE_NONE || !CDT.lock().is_valid_at(cap.cdt_node, cap.cdt_gen) {
            return Err(VmmError::CdtInvalid);
        }
        Ok(())
    }

    /// The §1.4/A1-D1 authority predicate for `SYS_VM_CREATE`: a
    /// `VirtioDevice`-family grant whose `object_ref` names a live,
    /// unconsumed virtualization-authority object (tagged — never a
    /// device-table index), carrying `WRITE`, with a valid CDT node.
    fn lookup_vm_authority(
        &self,
        root_cnode_id: u64,
        authority_cptr: u64,
    ) -> Result<Capability, VmmError> {
        let cap = self
            .lookup_slot_cap(root_cnode_id, authority_cptr)
            .ok_or(VmmError::NoAuthority)?;
        if cap.cap_type != CapType::VirtioDevice || !crate::vm::is_vm_authority_ref(cap.object_ref)
        {
            return Err(VmmError::NoAuthority);
        }
        if !cap.has_right(CapRights::WRITE) {
            return Err(VmmError::CapSpace(
                "virtualization authority cap missing WRITE right",
            ));
        }
        Self::require_valid_cdt(&cap)?;
        if !vm::vm_authority_is_live(cap.object_ref) {
            return Err(VmmError::NoAuthority);
        }
        Ok(cap)
    }

    /// Kernel-provisioned handoff of a virtualization-authority grant into
    /// `(dest_cnode, dest_slot)` — the `bind_virtio_to_cnode_slot`
    /// analogue (A1-D1). Mint-once; the cap gets a CDT root via
    /// `insert_cap_slot` so derived `Vm` caps hang under it (§1.4/§9.8).
    #[allow(dead_code)] // the B1 consumer-provisioning path calls this
    pub fn bind_vm_authority_to_cnode_slot(
        &mut self,
        root_cnode_id: u64,
        dest_cnode_cptr: u64,
        dest_slot: usize,
        authority_ref: u64,
    ) -> Result<(), VmmError> {
        let dest_cnode_cap = self
            .resolve_dest_cnode(root_cnode_id, dest_cnode_cptr)
            .map_err(VmmError::CapSpace)?;
        self.destination_slot_is_empty(dest_cnode_cap.object_ref, dest_slot)
            .map_err(VmmError::CapSpace)?;
        let cap = vm::mint_vm_authority_capability(authority_ref)?;
        self.insert_cap_slot(dest_cnode_cap.object_ref, dest_slot, cap, root_cnode_id)
            .map_err(VmmError::CapSpace)
    }

    /// `SYS_VM_CREATE` — §2.1 `Vm::create` behind the §1.4 authority gate.
    ///
    /// `backend`/`vm_state`/`gmem_state` come from `vm::probe_backend` +
    /// `vm::provision_*` (caller probed first — a probe failure creates
    /// nothing). Atomic under `CAP_SPACE`: every fallible check runs
    /// before any registry/CDT/slot mutation; the authority claim rolls
    /// back on failure. Returns the bound backend kind (`RAX` out).
    pub(crate) fn vm_create(
        &mut self,
        root_cnode_id: u64,
        authority_cptr: u64,
        dest_cnode_cptr: u64,
        dest_slot: usize,
        backend: VmmBackend,
        vm_state: VmBackendState,
        gmem_state: GmemBackendState,
    ) -> Result<u64, VmmError> {
        let authority_cap = self.lookup_vm_authority(root_cnode_id, authority_cptr)?;
        let dest_cnode_cap = self
            .resolve_dest_cnode(root_cnode_id, dest_cnode_cptr)
            .map_err(VmmError::CapSpace)?;
        self.destination_slot_is_empty(dest_cnode_cap.object_ref, dest_slot)
            .map_err(VmmError::CapSpace)?;

        // Consume the grant (§1.1: at most one Vm per component instance).
        vm::claim_vm_authority_for_create(authority_cap.object_ref)?;

        let mut gmem_id = 0u64;
        let mut vm_id = 0u64;
        let created = (|| {
            let gmem_handle = self.alloc_gmem(GuestMemoryObject {
                vm_id: 0, // patched below
                mappings: heapless::Vec::new(),
                flush_cpu_mask: AtomicU64::new(0),
                retired_asids: heapless::Vec::new(),
                flush_committed: AtomicBool::new(false),
                backend_state: gmem_state,
            })?;
            gmem_id = gmem_handle.id;
            let vm_handle = self.alloc_vm(VmObject {
                backend,
                lifecycle: VmLifecycle::Created,
                vcpu_table: [None; vm::MAX_VCPUS_PER_VM],
                gmem_id,
                run_cpu_mask: AtomicU64::new(0),
                authority_ref: authority_cap.object_ref,
                irq_injection: vm::IrqInjectionState::default(),
                msr_intercepts: heapless::Vec::new(),
                io_intercepts: heapless::Vec::new(),
                backend_state: vm_state,
            })?;
            vm_id = vm_handle.id;
            if let Some(gmem) = Self::get_object_mut(&mut self.gmems, gmem_id) {
                gmem.vm_id = vm_id;
            }
            // §1.4: the Vm cap is a CDT child of the authority grant —
            // revoking the grant cascade-kills every Vm it produced.
            let owner = self
                .cdt_principal(root_cnode_id)
                .map_err(VmmError::CapSpace)?;
            let (cdt_node, cdt_gen) =
                Self::derive_cdt_node(authority_cap.cdt_node, authority_cap.cdt_gen, owner)
                    .map_err(VmmError::CapSpace)?;
            // A-19-4 (§3.8): the first Vm cap never exceeds the authority
            // grant's rights.
            let mut vm_cap = Capability::for_object(
                CapType::Vm,
                created_cap_rights(CapType::Vm, authority_cap.rights),
                vm_handle,
            );
            vm_cap.cdt_node = cdt_node;
            vm_cap.cdt_gen = cdt_gen;
            self.insert_cap_slot(dest_cnode_cap.object_ref, dest_slot, vm_cap, root_cnode_id)
                .map_err(VmmError::CapSpace)?;
            Ok(backend.as_u64())
        })();

        if created.is_err() {
            // Fail-closed atomicity: no half-created object — registry
            // entries roll back (their Drop frees provisioned pages) and
            // the authority claim releases for retry.
            if gmem_id != 0 {
                self.gmems[(gmem_id - 1) as usize].object = None;
            }
            if vm_id != 0 {
                self.vms[(vm_id - 1) as usize].object = None;
            }
            vm::release_vm_authority_claim(authority_cap.object_ref);
        }
        created
    }

    /// R0.6 §2.3 creation-authority predicate: the source cap must be a
    /// `CapType::VirtioDevice` or `CapType::Vm` with `WRITE` and a valid
    /// CDT node. A tagged `VirtioDevice` (VM authority grant) is accepted
    /// because the device-family grant is the same source type used by
    /// `SYS_VM_CREATE` (A16-D-3).
    fn lookup_dma_creation_authority(
        &self,
        root_cnode_id: u64,
        authority_cptr: u64,
    ) -> Result<Capability, DmaDomainError> {
        let cap = self
            .lookup_slot_cap(root_cnode_id, authority_cptr)
            .ok_or(DmaDomainError::NoAuthority)?;
        let valid_type = cap.cap_type == CapType::VirtioDevice || cap.cap_type == CapType::Vm;
        if !valid_type || !cap.has_right(CapRights::WRITE) {
            return Err(DmaDomainError::NoAuthority);
        }
        if cap.cdt_node == CDT_NODE_NONE || !CDT.lock().is_valid_at(cap.cdt_node, cap.cdt_gen) {
            return Err(DmaDomainError::CdtInvalid);
        }
        // For a VirtioDevice source, reject raw device handles and accept
        // only a tagged virtualization-authority grant, exactly as for
        // `Vm::create` (A1-D1). A `Vm` cap is accepted directly.
        if cap.cap_type == CapType::VirtioDevice && !crate::vm::is_vm_authority_ref(cap.object_ref)
        {
            return Err(DmaDomainError::NoAuthority);
        }
        Ok(cap)
    }

    /// `SYS_DMA_DOMAIN_CREATE` — R0.6 §2.3: create a `DmaDomain` cap as a
    /// CDT child of a `VirtioDevice`-family grant or a `Vm` cap carrying
    /// `WRITE`. The new cap's rights are the authority's masked against
    /// the `R|W|G|V` family (A-19-4); `EXECUTE` is rejected by the insert
    /// funnel. Creation is bounded by the `DmaDomain` registry capacity
    /// (fail-closed `CapacityFull`).
    pub(crate) fn dma_domain_create(
        &mut self,
        root_cnode_id: u64,
        authority_cptr: u64,
        dest_cnode_cptr: u64,
        dest_slot: usize,
    ) -> Result<u64, DmaDomainError> {
        let authority_cap = self.lookup_dma_creation_authority(root_cnode_id, authority_cptr)?;
        let dest_cnode_cap = self
            .resolve_dest_cnode(root_cnode_id, dest_cnode_cptr)
            .map_err(DmaDomainError::CapSpace)?;
        self.destination_slot_is_empty(dest_cnode_cap.object_ref, dest_slot)
            .map_err(DmaDomainError::CapSpace)?;

        let domain_handle = self.alloc_dma_domain()?;
        // F-4: every post-allocation failure rolls the registry slot back —
        // mirrors `vm_create`; the orphan sweep is the backstop, not a
        // substitute for deterministic rollback.
        let owner = self
            .cdt_principal(root_cnode_id)
            .map_err(DmaDomainError::CapSpace)?;
        let (cdt_node, cdt_gen) =
            match Self::derive_cdt_node(authority_cap.cdt_node, authority_cap.cdt_gen, owner) {
                Ok(pair) => pair,
                Err(_) => {
                    self.dma_domains[(domain_handle.id - 1) as usize].object = None;
                    return Err(DmaDomainError::CapSpace("failed to derive CDT node"));
                }
            };
        // A-19-4 (§3.8, F-5): the first DmaDomain cap never exceeds the
        // creation authority's rights — a WRITE-only grant produces a
        // non-delegable domain.
        let mut domain_cap = Capability::for_object(
            CapType::DmaDomain,
            created_cap_rights(CapType::DmaDomain, authority_cap.rights),
            domain_handle,
        );
        domain_cap.cdt_node = cdt_node;
        domain_cap.cdt_gen = cdt_gen;
        if let Err(err) = self
            .insert_cap_slot(
                dest_cnode_cap.object_ref,
                dest_slot,
                domain_cap,
                root_cnode_id,
            )
            .map_err(DmaDomainError::CapSpace)
        {
            self.dma_domains[(domain_handle.id - 1) as usize].object = None;
            return Err(err);
        }
        Ok(domain_handle.id)
    }

    /// Resolve and revalidate a `DmaDomain` cap for an operation that
    /// requires `right`.
    fn lookup_dma_domain_cap(
        &self,
        root_cnode_id: u64,
        domain_cptr: u64,
        right: CapRights,
    ) -> Result<Capability, DmaDomainError> {
        let cap = self
            .lookup_slot_cap(root_cnode_id, domain_cptr)
            .ok_or(DmaDomainError::CapSpace("no DmaDomain cap at cptr"))?;
        if cap.cap_type != CapType::DmaDomain {
            return Err(DmaDomainError::CapSpace("cap is not a DmaDomain"));
        }
        if !cap.has_right(right) {
            return Err(DmaDomainError::NoAuthority);
        }
        if cap.cdt_node == CDT_NODE_NONE || !CDT.lock().is_valid_at(cap.cdt_node, cap.cdt_gen) {
            return Err(DmaDomainError::CdtInvalid);
        }
        Ok(cap)
    }

    /// Resolve and revalidate a `Frame` cap for a mapping operation.
    fn lookup_dma_frame_cap(
        &self,
        root_cnode_id: u64,
        frame_cptr: u64,
    ) -> Result<Capability, DmaDomainError> {
        let cap = self
            .lookup_slot_cap(root_cnode_id, frame_cptr)
            .ok_or(DmaDomainError::CapSpace("no Frame cap at cptr"))?;
        if cap.cap_type != CapType::Frame {
            return Err(DmaDomainError::CapSpace("cap is not a Frame"));
        }
        if cap.cdt_node == CDT_NODE_NONE || !CDT.lock().is_valid_at(cap.cdt_node, cap.cdt_gen) {
            return Err(DmaDomainError::CdtInvalid);
        }
        Ok(cap)
    }

    /// R0.6 §2.5: `SYS_DMA_MAP`. Insert an IOVA → Frame mapping into a
    /// `DmaDomain`. The domain cap must have `WRITE`; the Frame cap must
    /// carry exactly the rights implied by the requested device perms.
    /// `GRANT` alone is never sufficient (A16-D-5).
    pub(crate) fn dma_domain_map(
        &mut self,
        root_cnode_id: u64,
        domain_cptr: u64,
        frame_cptr: u64,
        iova: u64,
        len: u64,
        perms: u8,
    ) -> Result<(), DmaDomainError> {
        const PAGE_SIZE: u64 = 4096;
        const PAGE_MASK: u64 = PAGE_SIZE - 1;
        const KNOWN_PERMS: u8 =
            crate::dma_domain::DMA_PERM_READ | crate::dma_domain::DMA_PERM_WRITE;

        let domain_cap =
            self.lookup_dma_domain_cap(root_cnode_id, domain_cptr, CapRights::WRITE)?;
        let frame_cap = self.lookup_dma_frame_cap(root_cnode_id, frame_cptr)?;

        // Permission validity and right amplification prevention.
        if perms == 0 || (perms & !KNOWN_PERMS) != 0 {
            return Err(DmaDomainError::InvalidArgument(
                "unknown DMA permission bits",
            ));
        }
        if (perms & crate::dma_domain::DMA_PERM_READ) != 0 && !frame_cap.has_right(CapRights::READ)
        {
            return Err(DmaDomainError::NoAuthority);
        }
        if (perms & crate::dma_domain::DMA_PERM_WRITE) != 0
            && !frame_cap.has_right(CapRights::WRITE)
        {
            return Err(DmaDomainError::NoAuthority);
        }

        // IOVA alignment, overflow, and frame-bounds checks.
        if len == 0 || iova & PAGE_MASK != 0 || len & PAGE_MASK != 0 {
            return Err(DmaDomainError::InvalidArgument(
                "iova/len not page-aligned or zero",
            ));
        }
        let end = iova
            .checked_add(len)
            .ok_or(DmaDomainError::InvalidArgument("iova overflow"))?;
        let _ = end;

        let frame = self
            .frame_object(frame_cap.object_ref)
            .ok_or(DmaDomainError::CapSpace("Frame object missing"))?;
        let frame_len = 1u64 << frame.size_bits();
        if len > frame_len {
            return Err(DmaDomainError::InvalidArgument(
                "mapping exceeds Frame size",
            ));
        }

        let domain_id = domain_cap.object_ref;
        let domain = self
            .dma_domain_object_mut(domain_id)
            .ok_or(DmaDomainError::CapSpace("DmaDomain object missing"))?;

        if !matches!(
            domain.lifecycle,
            crate::dma_domain::DmaDomainLifecycle::Created
                | crate::dma_domain::DmaDomainLifecycle::Active
        ) {
            return Err(DmaDomainError::InvalidState(
                "DmaDomain not in an active lifecycle",
            ));
        }

        // Reject overlapping IOVA ranges.
        for mapping in domain.mappings.iter() {
            let m_end = mapping.iova + mapping.len; // no overflow: both aligned
            if iova < m_end && mapping.iova < end {
                return Err(DmaDomainError::InvalidArgument("IOVA overlap"));
            }
        }

        if domain.mappings.is_full() {
            return Err(DmaDomainError::RegistryFull("DmaDomain mapping table"));
        }

        let mapping = crate::dma_domain::DmaMapping {
            iova,
            frame_ref: frame_cap.object_ref,
            len,
            perms,
        };
        domain
            .mappings
            .push(mapping)
            .map_err(|_| DmaDomainError::RegistryFull("DmaDomain mapping table"))?;
        if domain.lifecycle == crate::dma_domain::DmaDomainLifecycle::Created {
            domain.lifecycle = crate::dma_domain::DmaDomainLifecycle::Active;
        }

        // Retain the frame: increment the DMA reference count.
        let frame = self
            .frame_object_mut(frame_cap.object_ref)
            .ok_or(DmaDomainError::CapSpace("Frame object missing"))?;
        frame.dma_ref_count = frame.dma_ref_count.checked_add(1).unwrap_or(u32::MAX);

        Ok(())
    }

    /// R0.6 §2.5: `SYS_DMA_UNMAP`. Remove an exact IOVA → Frame mapping.
    /// The domain cap must have `WRITE`.
    pub(crate) fn dma_domain_unmap(
        &mut self,
        root_cnode_id: u64,
        domain_cptr: u64,
        iova: u64,
        len: u64,
    ) -> Result<(), DmaDomainError> {
        let domain_cap =
            self.lookup_dma_domain_cap(root_cnode_id, domain_cptr, CapRights::WRITE)?;
        let domain_id = domain_cap.object_ref;
        let domain = self
            .dma_domain_object_mut(domain_id)
            .ok_or(DmaDomainError::CapSpace("DmaDomain object missing"))?;

        if !matches!(
            domain.lifecycle,
            crate::dma_domain::DmaDomainLifecycle::Created
                | crate::dma_domain::DmaDomainLifecycle::Active
                | crate::dma_domain::DmaDomainLifecycle::Quiesced
        ) {
            return Err(DmaDomainError::InvalidState(
                "DmaDomain not in an active or quiesced lifecycle",
            ));
        }

        let idx = domain
            .mappings
            .iter()
            .position(|m| m.iova == iova && m.len == len)
            .ok_or(DmaDomainError::InvalidArgument("no exact mapping"))?;
        let mapping = domain.mappings.remove(idx);

        let frame = self
            .frame_object_mut(mapping.frame_ref)
            .ok_or(DmaDomainError::CapSpace("Frame object missing"))?;
        frame.dma_ref_count = frame.dma_ref_count.saturating_sub(1);

        Ok(())
    }

    /// R0.6 §3.2: `SYS_DMA_DOMAIN_QUIESCE`.  Kernel-enforced quiescence of
    /// a `DmaDomain`.  The domain cap must have `WRITE`.
    ///
    /// Without an `iommu-program` backend, the only success path is a
    /// domain with no attached devices: there is no device context to
    /// re-point and no cached IOTLB state.  Any attached device makes the
    /// quiesce fail-closed to `Quarantined` (no containment).
    pub(crate) fn dma_domain_quiesce(
        &mut self,
        root_cnode_id: u64,
        domain_cptr: u64,
    ) -> Result<(), DmaDomainError> {
        let domain_cap =
            self.lookup_dma_domain_cap(root_cnode_id, domain_cptr, CapRights::WRITE)?;
        self.kernel_quiesce_dma_domain(domain_cap.object_ref)
    }

    /// R-19-3 §3.5: kernel-initiated quiesce on a drained domain — the same
    /// §3.2 sequence the cap path runs, minus the cap lookup (the drain's
    /// entries have no surviving cap by construction). In the software
    /// model the sequence resolves on the lifecycle side: no
    /// `iommu-program` backend ⇒ an attached device is unprovable and the
    /// transition fails closed to `Quarantined` with
    /// `containment_confirmed = false`.
    /// REV-08: the transition itself lives in
    /// `kernel_quiesce_dma_domain_unlocked`; this wrapper runs it on the
    /// live object under the caller's CAP_SPACE hold (the cap-gated user
    /// path — `dma_domain_quiesce` — holds it legitimately).
    /// NEW-2 (§19.C2): is `phys` owned by the capability system? A live
    /// `FrameObject` at that base, or a page inside a live untyped's
    /// range. Bounded scan over the frame and untyped registries only —
    /// callers must NOT hold PMM (the only legal order is
    /// CAP_SPACE → PMM).
    pub(crate) fn cap_owns_phys(&self, phys: crate::mm::address::PhysAddr) -> bool {
        for slot in self.frames.iter() {
            if let Some(frame) = slot.object.as_ref() {
                if frame.phys_base == phys {
                    return true;
                }
            }
        }
        for slot in self.untypeds.iter() {
            if let Some(untyped) = slot.object.as_ref() {
                let base = untyped.base.as_u64();
                let p = phys.as_u64();
                if p >= base && p < base + untyped.size() {
                    return true;
                }
            }
        }
        false
    }

    /// C2-N1: drop every frame-mapping record that names the VSpace root
    /// `root` — called by `destroy_vspace` once the tables are dead.
    /// `unmap_frame_translations` retains a frame whose record owner is
    /// unregistered (the owner may be live but untracked), so teardown
    /// must retire a dead VSpace's records itself; otherwise each such
    /// record would pin its frame forever.
    pub(crate) fn drop_dead_vspace_records(&mut self, root: crate::mm::address::PhysAddr) {
        for slot in self.frames.iter_mut() {
            let Some(frame) = slot.object.as_mut() else {
                continue;
            };
            for opt in frame.mappings.iter_mut() {
                if opt.map_or(false, |m| m.vspace_root == root) {
                    *opt = None;
                }
            }
        }
    }

    /// NEW-1: release the park-gate `dying` latches on every vCPU of a
    /// Vm — used when a Vm candidate survives (referenced or pinned) so
    /// its parked vCPUs stay runnable. The table is copied first so the
    /// immutable Vm borrow ends before the mutable vCPU borrows.
    fn unlatch_vm_vcpus(&mut self, vm_id: u64) {
        let Some(vm_obj) = self.vm_object(vm_id) else {
            return;
        };
        let table = vm_obj.vcpu_table;
        for vcpu_id in table.iter().flatten() {
            if let Some(vcpu) = self.vcpu_object_mut(*vcpu_id) {
                vcpu.latch.lock().dying = false;
            }
        }
    }

    fn kernel_quiesce_dma_domain(&mut self, domain_id: u64) -> Result<(), DmaDomainError> {
        let (lifecycle, has_devices) = {
            let domain = self
                .dma_domain_object_mut(domain_id)
                .ok_or(DmaDomainError::CapSpace("DmaDomain object missing"))?;
            (domain.lifecycle, !domain.attached_devices.is_empty())
        };
        let mut claim = DmaDomainClaim {
            pre_lifecycle: lifecycle,
            has_attached_devices: has_devices,
            already_eligible: false,
            post_lifecycle: lifecycle,
            post_containment_confirmed: false,
        };
        let result = kernel_quiesce_dma_domain_unlocked(&mut claim);
        // SEC-16-A: only a committed transition may write back. A refused
        // quiesce on an invalid pre-state (Quiescing/Quiesced/Faulted/
        // Quarantined) leaves `post_lifecycle == pre_lifecycle`; writing
        // `post_containment_confirmed` unconditionally would strip a live
        // A-16-5 attestation — any WRITE-cap holder could permanently pin
        // a teardown-eligible domain (nothing re-confirms containment in
        // the default build). The one refused transition that IS a state
        // change — the attached-devices fail-closed quarantine — still
        // lands because `post != pre` there.
        if result.is_ok() || claim.post_lifecycle != claim.pre_lifecycle {
            if let Some(domain) = self.dma_domain_object_mut(domain_id) {
                domain.lifecycle = claim.post_lifecycle;
                domain.containment_confirmed = claim.post_containment_confirmed;
            }
        }
        result
    }

    /// REV-08 / ruling 12 — drain step 1 (CLAIM) on a held space:
    /// revalidate the generation-exact handle; drop a stale entry
    /// (§3.11/7) or a still-referenced one WITHOUT quiescing (REV-04);
    /// a live non-eligible domain is moved to the claimed in-flight set
    /// and its quiesce inputs are snapshotted. A claimed entry cannot be
    /// re-claimed by a second drainer, and `DRAINING` already rejects
    /// re-entrant drains.
    fn claim_drain_entry(&mut self, handle: ObjectHandle) -> ClaimOutcome {
        if !self.slot_matches_handle(CapType::DmaDomain, handle) {
            return ClaimOutcome::Drop;
        }
        if self.object_referenced_valid(CapType::DmaDomain, handle) {
            return ClaimOutcome::Drop;
        }
        let Some(domain) = self.dma_domain_object(handle.id) else {
            return ClaimOutcome::Drop;
        };
        let eligible = matches!(
            domain.lifecycle,
            crate::dma_domain::DmaDomainLifecycle::Quiesced
        ) || (domain.lifecycle == crate::dma_domain::DmaDomainLifecycle::Quarantined
            && domain.containment_confirmed);
        if !eligible
            && !matches!(
                domain.lifecycle,
                crate::dma_domain::DmaDomainLifecycle::Created
                    | crate::dma_domain::DmaDomainLifecycle::Active
            )
        {
            // Quarantined-unconfirmed / Faulted / Quiescing — not
            // quiesceable; keep the deferred work (re-enqueue).
            return ClaimOutcome::Retain;
        }
        if CLAIMED_RECLAIM.lock().push(handle).is_err() {
            return ClaimOutcome::Retain; // bounded == table; unreachable
        }
        ClaimOutcome::Claimed(DmaDomainClaim {
            pre_lifecycle: domain.lifecycle,
            has_attached_devices: !domain.attached_devices.is_empty(),
            already_eligible: eligible,
            post_lifecycle: domain.lifecycle,
            post_containment_confirmed: domain.containment_confirmed,
        })
    }

    /// REV-08 / ruling 12 — drain step 3 (REACQUIRE + REVALIDATE + FREE)
    /// on a held space: release the claim, re-verify the generation and
    /// zero references under this hold, commit the quiesce snapshot iff
    /// the live lifecycle is still the claimed one (a divergent
    /// transition — e.g. a fault quarantine — wins and the entry retries
    /// on the fresh state), then free. A-16-5 stays enforced inside
    /// `free_dma_domain`.
    fn complete_drain_entry(
        &mut self,
        handle: ObjectHandle,
        claim: DmaDomainClaim,
        quiesced: bool,
    ) -> bool {
        {
            let mut claimed = CLAIMED_RECLAIM.lock();
            if let Some(pos) = claimed.iter().position(|h| *h == handle) {
                claimed.swap_remove(pos);
            }
        }
        if !self.slot_matches_handle(CapType::DmaDomain, handle) {
            return false; // freed or recycled meanwhile — nothing owed
        }
        if self.object_referenced(CapType::DmaDomain, handle) {
            // Re-authorized while claimed — not orphan work, drop.
            return false;
        }
        if !claim.already_eligible {
            let live_pre = self
                .dma_domain_object(handle.id)
                .map_or(false, |d| d.lifecycle == claim.pre_lifecycle);
            if !live_pre {
                // Another transition landed while we quiesced — re-run
                // on the fresh state next drain.
                let _ = enqueue_pending_reclaim(handle, PinReason::DomainNotEligible);
                mark_orphan_work();
                return false;
            }
            if let Some(domain) = self.dma_domain_object_mut(handle.id) {
                domain.lifecycle = claim.post_lifecycle;
                domain.containment_confirmed = claim.post_containment_confirmed;
            }
        }
        if !quiesced || self.reclaim_pins(CapType::DmaDomain, handle).is_some() {
            // Still retained — the claimed entry returns to the queue;
            // the flag marks live deferred work for the next drain.
            let _ = enqueue_pending_reclaim(handle, PinReason::DomainNotEligible);
            mark_orphan_work();
            return false;
        }
        let mut report = DestroyCspaceReport::empty();
        self.free_dma_domain(handle, &mut report)
    }

    /// R-19-3 §3.5 drain body over an already-held space — the host
    /// harness's mirror of `drain_pending_reclaim` (the kernel wrapper
    /// takes and releases `CAP_SPACE` per entry; here the space is
    /// exclusive so the rhythm degenerates safely). `DRAINING` guards
    /// re-entrance identically.
    #[cfg(test)]
    pub(crate) fn drain_pending_reclaim_for(&mut self) -> usize {
        if DRAINING.swap(true, Ordering::Acquire) {
            return 0;
        }
        let mut freed = 0usize;
        // Same batch discipline as the kernel wrapper: entries present at
        // call start are processed once; a mid-drain re-enqueue waits for
        // the next drain point (a permanently non-eligible domain must
        // not spin this loop).
        let mut batch: heapless::Vec<(ObjectHandle, PinReason), MAX_DMA_DOMAINS> =
            heapless::Vec::new();
        while let Some(entry) = PENDING_RECLAIM.lock().pop() {
            if batch.push(entry).is_err() {
                break;
            }
        }
        for (handle, _reason) in batch.into_iter() {
            let mut snapshot = match self.claim_drain_entry(handle) {
                ClaimOutcome::Drop => continue,
                ClaimOutcome::Retain => {
                    let _ = enqueue_pending_reclaim(handle, PinReason::DomainNotEligible);
                    continue;
                }
                ClaimOutcome::Claimed(c) => c,
            };
            let quiesced = snapshot.already_eligible
                || kernel_quiesce_dma_domain_unlocked(&mut snapshot).is_ok();
            if self.complete_drain_entry(handle, snapshot, quiesced) {
                freed += 1;
            }
        }
        // REV-03: same generic orphan progress as the kernel wrapper —
        // bounded sweeps until a full clean revolution or the visit cap.
        let mut visits = 0usize;
        let mut clean = 0usize;
        let mut rev_epoch = ORPHAN_STATE.load(Ordering::Acquire);
        while visits < REGISTRY_SLOTS_TOTAL && (ORPHAN_STATE.load(Ordering::Acquire) & 1) != 0 {
            let sweep = self.orphan_sweep(ORPHAN_SWEEP_BUDGET);
            // L07: same post-sweep wake discipline as the kernel
            // wrapper — the harness invokes `unblock_thread_at_gen`
            // directly (no CAP_SPACE is held here).
            drain_ipc_wakes();
            visits += sweep.visited;
            freed += sweep.freed;
            if sweep.retained == 0 {
                clean += sweep.visited;
                if clean >= REGISTRY_SLOTS_TOTAL {
                    // NEW-3 test seam: a concurrent set lands after the
                    // revolution's last sweep — the CAS must fail and the
                    // pending bit must survive.
                    #[cfg(test)]
                    if TEST_ORPHAN_MIDREV.swap(false, Ordering::AcqRel) {
                        mark_orphan_work();
                    }
                    if ORPHAN_STATE
                        .compare_exchange(
                            rev_epoch,
                            rev_epoch & !1,
                            Ordering::AcqRel,
                            Ordering::Acquire,
                        )
                        .is_err()
                    {
                        clean = 0;
                        rev_epoch = ORPHAN_STATE.load(Ordering::Acquire);
                    }
                }
            } else {
                clean = 0;
                rev_epoch = ORPHAN_STATE.load(Ordering::Acquire);
            }
        }
        DRAINING.store(false, Ordering::Release);
        freed
    }

    /// R-19-3 §3.5 test seam: queue depth for the dedup/capacity tests.
    #[cfg(test)]
    pub(crate) fn pending_reclaim_len() -> usize {
        PENDING_RECLAIM.lock().len()
    }

    /// R-19-3 §3.11/5 test seam: hold the drain guard to prove idempotence.
    #[cfg(test)]
    pub(crate) fn test_force_draining(v: bool) {
        DRAINING.store(v, Ordering::Release);
    }

    /// REV-03/REV-09 test seams: inspect/drive the orphan-work signal and
    /// inject Phase-B failures (reclaim-pass error, free-helper refusal).
    #[cfg(test)]
    pub(crate) fn test_orphan_work_pending() -> bool {
        (ORPHAN_STATE.load(Ordering::Acquire) & 1) != 0
    }

    #[cfg(test)]
    pub(crate) fn test_set_orphan_work_pending(v: bool) {
        if v {
            mark_orphan_work();
        } else {
            ORPHAN_STATE.fetch_and(!1, Ordering::AcqRel);
        }
    }

    /// NEW-3 test seam: arm the mid-revolution set inside the drain loop.
    #[cfg(test)]
    pub(crate) fn test_arm_orphan_midrev() {
        TEST_ORPHAN_MIDREV.store(true, Ordering::Release);
    }

    #[cfg(test)]
    pub(crate) fn test_set_reclaim_pass_err(v: bool) {
        TEST_RECLAIM_PASS_ERR.store(v, Ordering::Release);
    }

    #[cfg(test)]
    pub(crate) fn test_set_free_helper_fail(v: bool) {
        TEST_FREE_HELPER_FAIL.store(v, Ordering::Release);
    }

    /// REV-07 test seam: the queued entry's generation for a slot.
    #[cfg(test)]
    pub(crate) fn pending_reclaim_entry_gen(slot_id: u64) -> Option<u32> {
        PENDING_RECLAIM
            .lock()
            .iter()
            .find(|(h, _)| h.id == slot_id)
            .map(|(h, _)| h.generation)
    }

    /// REV-08 test seams: the claimed in-flight set — inspect its depth
    /// and fabricate a claimed entry (a second drainer's in-flight work).
    #[cfg(test)]
    pub(crate) fn claimed_reclaim_len() -> usize {
        CLAIMED_RECLAIM.lock().len()
    }

    #[cfg(test)]
    pub(crate) fn test_force_claimed(handle: ObjectHandle) {
        let _ = CLAIMED_RECLAIM.lock().push(handle);
    }

    /// R-19-3 test seam: the queue is kernel-global — tests flush it
    /// directly in setup so no sibling test's leftovers leak across.
    #[cfg(test)]
    pub(crate) fn test_clear_pending_reclaim() {
        PENDING_RECLAIM.lock().clear();
        CLAIMED_RECLAIM.lock().clear();
    }

    /// R0.6 §4.5: process a DMA fault against a `DmaDomain`.  This is the
    /// kernel-side path called by the IOMMU fault handler; host tests may
    /// inject a fault directly.  The first fault is recorded in the circular
    /// log; the log head is never overwritten until the domain is quarantined.
    ///
    /// Without an `iommu-program` backend the device DTE re-point and IOTLB
    /// flush cannot be proven, so the quarantine attempt always fails closed
    /// (`containment_confirmed = false`).  With a backend, the same path
    /// succeeds and sets `containment_confirmed = true`.
    pub(crate) fn dma_domain_process_fault(
        &mut self,
        domain_id: u64,
        reason: u64,
        iova: u64,
        device_attachment_id: u64,
    ) {
        // Record the first fault and increment the count, then release the
        // borrow so the quarantine attempt can re-borrow `self`.
        let (notif_binding, lifecycle, fault_count, budget, cur_containment) = {
            let Some(domain) = self.dma_domain_object_mut(domain_id) else {
                return;
            };

            if domain.fault_log.is_empty() {
                let _ = domain.fault_log.push(crate::dma_domain::DmaFault {
                    reason,
                    iova,
                    device_attachment_id,
                });
            }
            domain.fault_count = domain.fault_count.saturating_add(1);

            (
                domain.notification,
                domain.lifecycle,
                domain.fault_count,
                domain.quarantine_budget,
                domain.containment_confirmed,
            )
        };

        let (next_lifecycle, containment_confirmed) = match lifecycle {
            crate::dma_domain::DmaDomainLifecycle::Quiescing => {
                // A fault during quiesce aborts the attempt and quarantines
                // the domain immediately (R-16-3).
                (crate::dma_domain::DmaDomainLifecycle::Quarantined, false)
            }
            crate::dma_domain::DmaDomainLifecycle::Created
            | crate::dma_domain::DmaDomainLifecycle::Active
            | crate::dma_domain::DmaDomainLifecycle::Quiesced
            | crate::dma_domain::DmaDomainLifecycle::Faulted => {
                if fault_count >= budget {
                    // Enter the transient Faulted state while attempting the
                    // device-quarantine action (§4.5 step 2/3).
                    let success = self.dma_domain_attempt_quarantine(domain_id);
                    (crate::dma_domain::DmaDomainLifecycle::Quarantined, success)
                } else {
                    // SEC-16-B: entering `Faulted` discards any prior
                    // containment attestation — the observed fault
                    // post-dates the quiesce-time proof.
                    (crate::dma_domain::DmaDomainLifecycle::Faulted, false)
                }
            }
            crate::dma_domain::DmaDomainLifecycle::Quarantined => {
                // Already terminal; nothing changes — SEC-16-B: the
                // containment attestation rides through verbatim. A
                // post-quarantine fault (the containment mechanism working
                // as intended under a blocked context) must never strip
                // teardown eligibility.
                (
                    crate::dma_domain::DmaDomainLifecycle::Quarantined,
                    cur_containment,
                )
            }
        };

        {
            let Some(domain) = self.dma_domain_object_mut(domain_id) else {
                return;
            };
            domain.lifecycle = next_lifecycle;
            if matches!(
                next_lifecycle,
                crate::dma_domain::DmaDomainLifecycle::Quarantined
                    | crate::dma_domain::DmaDomainLifecycle::Faulted
            ) {
                domain.containment_confirmed = containment_confirmed;
            }

            // §4.6 owner notification: word0 (reason) + label (domain hint),
            // no capability slots.
            if let Some(binding) = notif_binding {
                // R-16-D: the fault word may only reach the notification
                // instance the binding was minted for — (index, generation)
                // exact. A bound object that has since been freed (whether
                // or not its slot was recycled) is generation-mismatched or
                // empty and must never be signaled.
                let live = self
                    .registry_live_generation(CapType::Notification, binding.id)
                    == Some(binding.generation);
                if live {
                    if let Some(notif) = self.notification_mut(binding.id) {
                        // Pack fault reason into low 32 bits and the domain id as a
                        // source hint into the high 32 bits.
                        let word = (reason & 0xffff_ffff) | ((domain_id & 0xffff_ffff) << 32);
                        // L03-IPC (dequeue→wake sweep): `signal` pops the
                        // first live waiter and returns its `PoppedPeer`
                        // receipt — dropping it here would strand the thread:
                        // unlinked from the queue yet still parked in
                        // `BlockedOnNotification` with no timeout armed.
                        // Complete the signal-side contract exactly like the
                        // SYS_SIGNAL arm: prove the slot still names the
                        // popped generation, drain the word, and store the
                        // bits atomically with the generation-gated wake.
                        if let Some(waiter) = notif.signal(word) {
                            let waiter_live =
                                crate::sched::scheduler::with_tcb_mut(waiter.idx, |tcb| {
                                    tcb.generation == waiter.generation
                                        && !tcb.dying
                                        && tcb.state
                                            == crate::sched::tcb::ThreadState::BlockedOnNotification
                                })
                                .unwrap_or(false);
                            if waiter_live {
                                // `None` means a racing drain emptied the
                                // word and `wait()` atomically re-parked the
                                // waiter — it is linked again, so waking it
                                // would leave stale links. Only a real
                                // drained word wakes.
                                if let Some(val) = notif.wait(waiter.idx) {
                                    crate::sched::scheduler::unblock_thread_at(
                                        waiter.idx,
                                        Some(waiter.generation),
                                        |e| {
                                            if e.tcb.state
                                                == crate::sched::tcb::ThreadState::BlockedOnNotification
                                            {
                                                e.tcb.notification_bits = val;
                                                true
                                            } else {
                                                false
                                            }
                                        },
                                    );
                                }
                            }
                        }
                    }
                } else {
                    // The bound instance is dead; a registry slot generation
                    // never goes backwards, so this binding can never become
                    // live again — release it rather than leave a stale
                    // pointer riding every future fault.
                    if let Some(domain) = self.dma_domain_object_mut(domain_id) {
                        domain.notification = None;
                    }
                }
            }
        }
    }

    /// R0.6 §4.5: attempt to re-point every attached device to the blocked
    /// context and flush the domain-scoped IOTLB.  Returns `true` only when
    /// the complete sequence can be proven.  In the default (TCG-only) build
    /// no `iommu-program` backend is compiled, so the attempt fails closed.
    fn dma_domain_attempt_quarantine(&mut self, domain_id: u64) -> bool {
        let Some(domain) = self.dma_domain_object(domain_id) else {
            return false;
        };

        // Hardware steps are behind the `iommu-program` feature chain.
        // Without a programmed backend the transition is not provable.
        #[cfg(feature = "iommu-program")]
        {
            for &token in domain.attached_devices.iter() {
                let _ = token;
                // F-15-2 / F-15-8: real DTE/context re-point and IOTLB flush
                // evidence lives here and is host-gated.
            }
        }

        #[cfg(not(feature = "iommu-program"))]
        {
            let _ = domain_id;
            return false;
        }

        #[cfg(feature = "iommu-program")]
        {
            false
        }
    }

    /// R0.6 §4.3/§4.6: `SYS_DMA_DOMAIN_GETFAULT` — read-only poll of the
    /// first recorded fault record.  Requires `READ` on the domain cap.
    pub(crate) fn dma_domain_get_fault(
        &self,
        root_cnode_id: u64,
        domain_cptr: u64,
    ) -> Result<Option<crate::dma_domain::DmaFault>, DmaDomainError> {
        let domain_cap = self.lookup_dma_domain_cap(root_cnode_id, domain_cptr, CapRights::READ)?;
        let domain_id = domain_cap.object_ref;
        let domain = self
            .dma_domain_object(domain_id)
            .ok_or(DmaDomainError::CapSpace("DmaDomain object missing"))?;
        Ok(domain.fault_log.first().copied())
    }

    /// R0.6 §4.6: `SYS_DMA_DOMAIN_BIND_NOTIFICATION` — bind a
    /// `Notification` object the caller already holds to the domain's
    /// asynchronous fault sink (`domain.notification`).
    ///
    /// Gates, all fail-closed before any mutation:
    ///   * the `DmaDomain` cap must carry `WRITE` (the binding mutates
    ///     the domain's fault surface — same right class as quiesce and
    ///     detach, never the read-only `GETFAULT` tier);
    ///   * the `Notification` cap must carry `WRITE` — the
    ///     signal-authority right `SYS_INTERRUPT_BIND` also requires of
    ///     its notification;
    ///   * owner-scope: both cptrs resolve inside the caller's own
    ///     CSpace root, so the binder can only ever wire a notification
    ///     it holds — the bind grants no new authority (ADR-0010 /
    ///     §4.6: the fault word carries word0+label only, no caps);
    ///   * bounds/liveness: the notification must resolve to a live
    ///     registry instance; the stored binding is its
    ///     generation-exact `ObjectHandle` (R-16-D), so a fault can
    ///     never reach a recycled occupant.
    ///
    /// Re-binding replaces the previous binding; there is no unbind
    /// verb — freeing/revoking the notification deadens the binding and
    /// the fault path releases it on first use, and domain teardown
    /// drops it with the object. Binding is permitted in every
    /// lifecycle state on purpose: post-quarantine faults still signal
    /// (the containment mechanism working is exactly what the owner
    /// needs to observe), and the binding is bookkeeping only — the
    /// quarantine decision is made at fault time, not by the sink.
    pub(crate) fn dma_domain_bind_notification(
        &mut self,
        root_cnode_id: u64,
        domain_cptr: u64,
        notification_cptr: u64,
    ) -> Result<(), DmaDomainError> {
        let domain_cap =
            self.lookup_dma_domain_cap(root_cnode_id, domain_cptr, CapRights::WRITE)?;
        let domain_id = domain_cap.object_ref;

        let notif_cap = self
            .lookup_slot_cap(root_cnode_id, notification_cptr)
            .ok_or(DmaDomainError::CapSpace("no Notification cap at cptr"))?;
        if notif_cap.cap_type != CapType::Notification {
            return Err(DmaDomainError::CapSpace("cap is not a Notification"));
        }
        if !notif_cap.has_right(CapRights::WRITE) {
            return Err(DmaDomainError::NoAuthority);
        }
        // Defence-in-depth edge revalidation, mirroring
        // `lookup_dma_domain_cap` (`lookup_slot_cap` already gates on it).
        if notif_cap.cdt_node == CDT_NODE_NONE
            || !CDT.lock().is_valid_at(notif_cap.cdt_node, notif_cap.cdt_gen)
        {
            return Err(DmaDomainError::CdtInvalid);
        }

        // Read the authoritative handle from the registry slot (not the
        // cap) so the stored binding is the exact (index, generation)
        // pair the fault path revalidates against the slot.
        let binding = self
            .live_handle(CapType::Notification, notif_cap.object_ref)
            .ok_or(DmaDomainError::CapSpace("Notification object missing"))?;

        let domain = self
            .dma_domain_object_mut(domain_id)
            .ok_or(DmaDomainError::CapSpace("DmaDomain object missing"))?;
        domain.notification = Some(binding);
        Ok(())
    }

    /// R0.6 §6: `SYS_DMA_ATTACH_DEVICE(domain_cptr, device_cptr)`.
    ///
    /// Requires `WRITE` on the `DmaDomain` cap and a non-tagged
    /// `VirtioDevice` cap as the §6.4 authority presentation.  The kernel
    /// gathers the `IommuAssignmentInput` internally (A-17-a), consults the
    /// `DeviceBroker` policy (A-17-b), and then enforces the §5.1 IR
    /// precondition.  In Phase 18 the IR gate is always a typed
    /// `UnsupportedBackend` refusal — no real device is ever attached.
    pub(crate) fn dma_domain_attach_device(
        &mut self,
        root_cnode_id: u64,
        domain_cptr: u64,
        device_cptr: u64,
    ) -> Result<(), DmaDomainError> {
        #[cfg(not(test))]
        {
            let _ = (root_cnode_id, domain_cptr, device_cptr);
            return Err(DmaDomainError::UnsupportedBackend(
                "device attach requires a host/virtio+broker profile not present in this kernel build",
            ));
        }

        #[cfg(test)]
        {
            let domain_cap =
                self.lookup_dma_domain_cap(root_cnode_id, domain_cptr, CapRights::WRITE)?;
            let domain_id = domain_cap.object_ref;

            let device_cap = self
                .lookup_slot_cap(root_cnode_id, device_cptr)
                .ok_or(DmaDomainError::CapSpace("no device cap at cptr"))?;
            if device_cap.cap_type != CapType::VirtioDevice {
                return Err(DmaDomainError::InvalidArgument(
                    "device cap is not a VirtioDevice",
                ));
            }
            if !device_cap.has_right(CapRights::READ) {
                return Err(DmaDomainError::NoAuthority);
            }
            if crate::vm::is_vm_authority_ref(device_cap.object_ref) {
                return Err(DmaDomainError::InvalidArgument(
                    "VirtioDevice cap is a VM authority ref",
                ));
            }

            let (pci_bdf, device_id) = {
                let Some(inner) =
                    crate::virtio::handoff::with_entry(device_cap.object_ref, |entry| {
                        if !entry.active {
                            return None;
                        }
                        let bdf = entry.bdf;
                        let pci_bdf =
                            PciBdf::new(bdf.segment, bdf.bus, bdf.device, bdf.function).ok()?;
                        let device_id = DeviceId::Pci(pci_bdf);
                        Some((pci_bdf, device_id))
                    })
                else {
                    return Err(DmaDomainError::InvalidState("VirtioDevice entry not found"));
                };
                inner.ok_or(DmaDomainError::InvalidState(
                    "VirtioDevice entry is not active",
                ))?
            };

            // A16-D-13 / §6.6: a device already recorded as attached to any
            // domain cannot be attached to another until the previous domain is
            // quiesced and detached.
            let candidate_attachment_id =
                DeviceAttachmentId::from_device_id(device_id).map_err(|_| {
                    DmaDomainError::InvalidArgument("could not derive device attachment id")
                })?;
            if self
                .dma_domains
                .iter()
                .filter_map(|s| s.object.as_ref())
                .any(|d| {
                    d.attached_devices
                        .iter()
                        .any(|t| t.attachment_id().get() == candidate_attachment_id.get())
                })
            {
                return Err(DmaDomainError::InvalidState(
                    "device already attached to a non-quiesced domain",
                ));
            }

            // A-17-a: kernel-gathered `IommuAssignmentInput`; no caller data.
            let input = {
                // B1 host tests may install a synthetic device tree directly
                // (see `B1_TEST_DEVICE_TREE`) because `PHASE2_STATE` is a
                // one-shot `spin::Once` shared with unrelated phase-2 tests.
                let test_tree = B1_TEST_DEVICE_TREE.lock();
                let tree = test_tree
                    .as_deref()
                    .or_else(|| PHASE2_STATE.get().map(|s| &s.device_tree));
                let (coverage, iommu_unit) = match tree {
                    Some(tree) => {
                        let coverage = resolve_protection(tree, &device_id);
                        let iommu_unit = tree.resolve_device_iommu(&device_id);
                        (coverage, iommu_unit)
                    }
                    None => (DeviceProtection::Blocked, None),
                };
                IommuAssignmentInput {
                    device_id,
                    bdf: Some(pci_bdf),
                    coverage,
                    iommu_unit,
                    // Host-mirror fixtures: the synthetic device tree is the
                    // kernel's own model, and the §6.5 predicates are known
                    // absent in these controlled tests.  Production kernels
                    // (`not(test)`) short-circuit to UnsupportedBackend before
                    // reaching this path; real `iommu-program` builds gather
                    // live PCI evidence instead of these defaults.
                    downstream_port_translates_p2p: true,
                    acs: IommuAcsEvidence {
                        peer_forwarding_disabled: Some(true),
                    },
                    peer_group: None,
                    peer_group_members_assigned: false,
                    unsafe_capabilities: IommuUnsafeCapabilities {
                        sriov_enabled: Some(false),
                        ari_enabled: Some(false),
                        ats_enabled: Some(false),
                        pri_enabled: Some(false),
                        pasid_enabled: Some(false),
                    },
                }
            };

            // A-17-b: broker-issued `DmaDomainAuthority` is enforced through the
            // live `VirtioDevice` handoff entry; the actual `DmaDomainToken`
            // match is structural in `issue_dma_attachment` on the post-IR path.
            let broker_result = {
                let mut broker_guard = PHASE2_BROKER.lock();
                let Some(broker) = broker_guard.as_mut() else {
                    return Err(DmaDomainError::InvalidState(
                        "device broker not initialized",
                    ));
                };
                broker.may_be_assigned(&input)
            };

            match broker_result {
                Ok(IommuAssignmentResult::Assignable)
                | Ok(IommuAssignmentResult::AssignableWithPeerGroup { group: _ }) => {}
                Ok(IommuAssignmentResult::Blocked(_)) => {
                    return Err(DmaDomainError::InvalidState(
                        "device assignment blocked by platform policy",
                    ));
                }
                Err(BrokerError::UnknownDevice) => {
                    return Err(DmaDomainError::InvalidState(
                        "device not under broker custody",
                    ));
                }
                Err(BrokerError::InvalidStateTransition) => {
                    return Err(DmaDomainError::InvalidState(
                        "device not in assignable lifecycle",
                    ));
                }
                Err(_) => {
                    return Err(DmaDomainError::InvalidState(
                        "device broker refused assignment",
                    ));
                }
            }

            // §5.1 IR precondition: no interrupt-remapping implementation exists
            // in Phase 18, so real-device attach always refuses fail-closed.
            Err(DmaDomainError::UnsupportedBackend(
                "interrupt remapping is a precondition for device assignment and is not available in this phase",
            ))
        }
    }

    /// R0.6 §6.6: `SYS_DMA_DETACH_DEVICE(domain_cptr, device_cptr)`.
    ///
    /// Requires `WRITE` on the `DmaDomain` cap and the matching
    /// `VirtioDevice` cap.  The device must already be recorded as attached.
    /// Hardware re-point/flush/poll steps are behind the `iommu-program`
    /// feature chain; the default profile has no attached devices and only
    /// ever sees `InvalidState` or the bookkeeping-only success path.
    pub(crate) fn dma_domain_detach_device(
        &mut self,
        root_cnode_id: u64,
        domain_cptr: u64,
        device_cptr: u64,
    ) -> Result<(), DmaDomainError> {
        #[cfg(not(test))]
        {
            let _ = (root_cnode_id, domain_cptr, device_cptr);
            return Err(DmaDomainError::UnsupportedBackend(
                "device detach requires a host/virtio+broker profile not present in this kernel build",
            ));
        }

        #[cfg(test)]
        {
            let domain_cap =
                self.lookup_dma_domain_cap(root_cnode_id, domain_cptr, CapRights::WRITE)?;
            let domain_id = domain_cap.object_ref;

            let device_cap = self
                .lookup_slot_cap(root_cnode_id, device_cptr)
                .ok_or(DmaDomainError::CapSpace("no device cap at cptr"))?;
            if device_cap.cap_type != CapType::VirtioDevice {
                return Err(DmaDomainError::InvalidArgument(
                    "device cap is not a VirtioDevice",
                ));
            }
            if !device_cap.has_right(CapRights::READ) {
                return Err(DmaDomainError::NoAuthority);
            }
            if crate::vm::is_vm_authority_ref(device_cap.object_ref) {
                return Err(DmaDomainError::InvalidArgument(
                    "VirtioDevice cap is a VM authority ref",
                ));
            }

            let device_id = {
                let Some(device_id) =
                    crate::virtio::handoff::with_entry(device_cap.object_ref, |entry| {
                        if !entry.active {
                            return None;
                        }
                        let bdf = entry.bdf;
                        let pci_bdf =
                            PciBdf::new(bdf.segment, bdf.bus, bdf.device, bdf.function).ok()?;
                        Some(DeviceId::Pci(pci_bdf))
                    })
                else {
                    return Err(DmaDomainError::InvalidState("VirtioDevice entry not found"));
                };
                device_id.ok_or(DmaDomainError::InvalidState(
                    "VirtioDevice entry is not active",
                ))?
            };

            let attachment_id = DeviceAttachmentId::from_device_id(device_id).map_err(|_| {
                DmaDomainError::InvalidArgument("could not derive device attachment id")
            })?;

            let domain = self
                .dma_domain_object_mut(domain_id)
                .ok_or(DmaDomainError::CapSpace("DmaDomain object missing"))?;
            let domain_token = domain.broker_token();

            // F-10: the recorded attachment is (device, domain,
            // generation)-scoped — a record minted against a previous
            // epoch of this domain cannot match the live broker token.
            let pos = domain
                .attached_devices
                .iter()
                .position(|t| {
                    t.attachment_id() == attachment_id && t.domain() == domain_token
                })
                .ok_or(DmaDomainError::InvalidState(
                    "device not attached to this domain",
                ))?;

            // F-16 (19.18b): polarity corrected. Without a programmable
            // IOMMU backend there is no DTE/context re-point and no
            // IOTLB-flush proof — the recorded attachment and the
            // broker's claim are the only authoritative evidence, so
            // detach MUST refuse. The bookkeeping mutation lives
            // exclusively in the `iommu-program` arm, behind the
            // re-point proof. A-18-c: `attached_devices` has no
            // production writer, so this cfg(test) body is reachable
            // only in host tests — the polarity is closed NOW so that
            // moving this gate into a production attach path cannot
            // reintroduce the fail-open default.
            #[cfg(not(feature = "iommu-program"))]
            {
                let _ = pos;
                let _ = domain_id;
                return Err(DmaDomainError::UnsupportedBackend(
                    "device detach requires a programmable IOMMU backend \
                     (iommu-program) — no DTE/context re-point proof exists",
                ));
            }

            #[cfg(feature = "iommu-program")]
            {
                // The re-point/flush proof is not implemented in this
                // phase; the helper refuses fail-closed and the
                // mutation below is unreachable until it lands. Do NOT
                // move the mutation ahead of the `?` — the record must
                // stay authoritative until hardware state is proven.
                dma_detach_repoint_proven(device_id, domain_id)?;
                domain.attached_devices.remove(pos);
                if let Some(broker) = PHASE2_BROKER.lock().as_mut() {
                    // F-10: the clear is scoped to this domain's live
                    // broker token — a stale or foreign domain cannot
                    // re-arm the device's issuance.
                    let _ = broker.clear_dma_attachment(device_id, domain_token);
                }
                Ok(())
            }
        }
    }

    /// `SYS_DMA_DOMAIN_INVALIDATE(domain_cptr, iova, len)` — verb 68 of
    /// the `DMA_DETACH_REPOINT_CONTRACT` §5 amendment (F-19): explicit
    /// domain-scoped IOTLB invalidation through the real backend ops.
    ///
    /// Gate order — every refusal precedes any unit touch:
    ///   1. `WRITE` on the `DmaDomain` cap, resolved generation-exactly
    ///      (`lookup_slot_cap` drops stale/recycled handles before the
    ///      slot's `Capability` is ever returned).
    ///   2. Range shape: page-aligned `iova`/`len`, nonzero `len`, and
    ///      a non-overflowing end — checked before the backend call so
    ///      the hardware never sees a malformed range.
    ///   3. The domain must hold a materialized IOMMU domain
    ///      (`iommu_domain` is bound only by a successful attach).
    ///   4. `invalidate_domain_iotlb` then re-checks the IOMMU-side
    ///      record — `GuestCandidate` + bound authority — before the
    ///      AMD-Vi `INVALIDATE_IOMMU_PAGES` (S=0 ranged / S=1 whole) or
    ///      VT-d DID-selective `IOTLB_IVT` (ECAP drain bits) issue.
    ///
    /// This verb mutates NO bookkeeping — the invalidation IS the
    /// operation — so a refusal can only ever be a typed error, never a
    /// half-applied state. No covering unit or an expired bounded poll
    /// surfaces `UnsupportedBackend` (fail-closed, matching detach).
    pub(crate) fn dma_domain_invalidate(
        &mut self,
        root_cnode_id: u64,
        domain_cptr: u64,
        iova: u64,
        len: u64,
    ) -> Result<(), DmaDomainError> {
        const PAGE_MASK: u64 = 4096 - 1;

        let domain_cap =
            self.lookup_dma_domain_cap(root_cnode_id, domain_cptr, CapRights::WRITE)?;

        // Range gates before any backend call — same shape as the
        // `dma_domain_map` bounds checks.
        if len == 0 || iova & PAGE_MASK != 0 || len & PAGE_MASK != 0 {
            return Err(DmaDomainError::InvalidArgument(
                "invalidate range must be page-aligned with nonzero len",
            ));
        }
        iova.checked_add(len)
            .ok_or(DmaDomainError::InvalidArgument("iova overflow"))?;

        let did = {
            let domain = self
                .dma_domain_object(domain_cap.object_ref)
                .ok_or(DmaDomainError::CapSpace("DmaDomain object missing"))?;
            // A Quiescing/Quiesced/Quarantined lifecycle is not refused
            // here on purpose: the IOMMU-side record is the authority on
            // whether the domain is still a live translation target, and
            // flushing stale DID-tagged entries for a torn-down domain
            // is harmless (over-invalidation is the safe direction).
            domain.iommu_domain.ok_or(DmaDomainError::InvalidState(
                "domain holds no materialized IOMMU domain",
            ))?
        };

        #[cfg(feature = "iommu-program")]
        {
            crate::iommu::invalidate_domain_iotlb(crate::iommu::DmaDomainId(did), iova, len)
                .map_err(|err| match err {
                    crate::iommu::IommuError::UnsupportedIommu => {
                        DmaDomainError::UnsupportedBackend(
                            "no IOMMU unit covers the domain's segment",
                        )
                    }
                    crate::iommu::IommuError::DomainNotFound => {
                        DmaDomainError::InvalidState("materialized IOMMU domain record is gone")
                    }
                    crate::iommu::IommuError::PermissionDenied => DmaDomainError::InvalidState(
                        "IOMMU domain not GuestCandidate or authority unbound",
                    ),
                    crate::iommu::IommuError::HardwareTimeout => {
                        DmaDomainError::UnsupportedBackend(
                            "domain-scoped IOTLB invalidation did not complete",
                        )
                    }
                    _ => DmaDomainError::UnsupportedBackend("domain-scoped invalidation failed"),
                })?;
            Ok(())
        }

        #[cfg(not(feature = "iommu-program"))]
        {
            let _ = did;
            Err(DmaDomainError::UnsupportedBackend(
                "domain-scoped invalidation requires a programmable IOMMU backend \
                 (iommu-program) — no IOTLB exists to invalidate",
            ))
        }
    }

    /// `SYS_DMA_DEVICE_QUIESCE(device_cptr)` — verb 69 of the
    /// `DMA_DETACH_REPOINT_CONTRACT` §5 amendment: the device-side
    /// quiesce proof that closes the posted-transaction residual a
    /// detach's IOMMU-pipeline evidence cannot bound.
    ///
    /// Gate order — every refusal precedes the hardware proof:
    ///   1. `WRITE` on the `VirtioDevice` cap (generation-exact —
    ///      `lookup_slot_cap` resolves nothing for a stale instance).
    ///   2. The device must have a LIVE attachment record — a token on
    ///      some domain whose `attachment_id` matches AND whose domain
    ///      scope is that domain's CURRENT broker token (the same
    ///      (device, domain, generation) scope detach enforces — a
    ///      record minted under a dead epoch never matches).
    ///   3. `handoff::quiesce_device` runs the proof: transport stop →
    ///      armed-queue drain → IOMMU event drain for the device's BDF
    ///      — and only then clears the armed-queue table.
    ///
    /// On failure NOTHING mutates: the attachment record, the domain's
    /// mappings/lifecycle, the window record, and every armed slot all
    /// survive. The verb is idempotent on success — a re-quiesce of an
    /// already-drained device re-runs the proofs and clears nothing.
    pub(crate) fn dma_device_quiesce(
        &mut self,
        root_cnode_id: u64,
        device_cptr: u64,
    ) -> Result<(), DmaDomainError> {
        #[cfg(not(test))]
        {
            let _ = (root_cnode_id, device_cptr);
            return Err(DmaDomainError::UnsupportedBackend(
                "device quiesce requires a host/virtio+broker profile not present in this kernel build",
            ));
        }

        #[cfg(test)]
        {
            let device_cap = self
                .lookup_slot_cap(root_cnode_id, device_cptr)
                .ok_or(DmaDomainError::CapSpace("no device cap at cptr"))?;
            if device_cap.cap_type != CapType::VirtioDevice {
                return Err(DmaDomainError::InvalidArgument(
                    "device cap is not a VirtioDevice",
                ));
            }
            if !device_cap.has_right(CapRights::WRITE) {
                return Err(DmaDomainError::NoAuthority);
            }
            if crate::vm::is_vm_authority_ref(device_cap.object_ref) {
                return Err(DmaDomainError::InvalidArgument(
                    "VirtioDevice cap is a VM authority ref",
                ));
            }

            let (device_id, handle) = {
                let Some(found) =
                    crate::virtio::handoff::with_entry(device_cap.object_ref, |entry| {
                        if !entry.active {
                            return None;
                        }
                        let bdf = entry.bdf;
                        let pci_bdf =
                            PciBdf::new(bdf.segment, bdf.bus, bdf.device, bdf.function).ok()?;
                        Some(DeviceId::Pci(pci_bdf))
                    })
                else {
                    return Err(DmaDomainError::InvalidState("VirtioDevice entry not found"));
                };
                (
                    found.ok_or(DmaDomainError::InvalidState(
                        "VirtioDevice entry is not active",
                    ))?,
                    device_cap.object_ref,
                )
            };

            let attachment_id = DeviceAttachmentId::from_device_id(device_id).map_err(|_| {
                DmaDomainError::InvalidArgument("could not derive device attachment id")
            })?;

            // The live attachment record: same (device, domain,
            // generation) scope as detach — the token's domain must be
            // the domain's CURRENT broker token. A device recorded only
            // against a dead domain epoch cannot prove quiescence for a
            // live teardown.
            let live_attachment = self
                .dma_domains
                .iter()
                .filter_map(|slot| slot.object.as_ref())
                .any(|domain| {
                    domain.attached_devices.iter().any(|token| {
                        token.attachment_id() == attachment_id
                            && token.domain() == domain.broker_token()
                    })
                });
            if !live_attachment {
                return Err(DmaDomainError::InvalidState(
                    "no live attachment record for this device",
                ));
            }

            // Hardware proof — transport stop, armed-queue drain, IOMMU
            // event drain — runs BEFORE any bookkeeping mutation inside
            // `quiesce_device`; a refusal below leaves every record
            // exactly as found.
            crate::virtio::handoff::quiesce_device(handle).map_err(|err| match err {
                crate::virtio::handoff::HandoffError::DeviceNotFound => {
                    DmaDomainError::InvalidState("VirtioDevice entry vanished")
                }
                crate::virtio::handoff::HandoffError::DeviceInactive => {
                    DmaDomainError::InvalidState("VirtioDevice entry is not active")
                }
                crate::virtio::handoff::HandoffError::OrderingViolation => {
                    DmaDomainError::UnsupportedBackend("device quiesce proof did not complete")
                }
                crate::virtio::handoff::HandoffError::Transport(_) => {
                    DmaDomainError::UnsupportedBackend("virtio transport stop did not complete")
                }
                _ => DmaDomainError::UnsupportedBackend("device quiesce failed"),
            })?;
            Ok(())
        }
    }

    /// `SYS_VCPU_CREATE` — §2.1 `Vcpu::create` requiring `WRITE` on the
    /// `Vm` cap (policy note). The vCPU lands in the `Vm`'s `vcpu_table`
    /// (insertion order = creation order) and its cap is a CDT child of
    /// the `Vm` cap's node. Returns the table index.
    pub(crate) fn vcpu_create(
        &mut self,
        root_cnode_id: u64,
        vm_cptr: u64,
        dest_cnode_cptr: u64,
        dest_slot: usize,
    ) -> Result<u64, VmmError> {
        let vm_cap = self
            .lookup_slot_cap(root_cnode_id, vm_cptr)
            .ok_or(VmmError::VmNotFound)?;
        if vm_cap.cap_type != CapType::Vm || !vm_cap.has_right(CapRights::WRITE) {
            return Err(VmmError::CapSpace("vm capability missing WRITE right"));
        }
        Self::require_valid_cdt(&vm_cap)?;
        let dest_cnode_cap = self
            .resolve_dest_cnode(root_cnode_id, dest_cnode_cptr)
            .map_err(VmmError::CapSpace)?;
        self.destination_slot_is_empty(dest_cnode_cap.object_ref, dest_slot)
            .map_err(VmmError::CapSpace)?;

        let vm_id = vm_cap.object_ref;
        // All fallible checks before any registry/table mutation: free
        // table slot, provision the execution context (Vmcs /
        // VmcbPage+ASID — allocation failure leaves nothing behind), and
        // derive the CDT child node (§1.4) up front.
        let table_slot = {
            let vm = self.vm_object(vm_id).ok_or(VmmError::VmNotFound)?;
            vm.vcpu_table
                .iter()
                .position(Option::is_none)
                .ok_or(VmmError::VcpuTableFull)?
        };
        let owner = self
            .cdt_principal(root_cnode_id)
            .map_err(VmmError::CapSpace)?;
        let (cdt_node, cdt_gen) =
            Self::derive_cdt_node(vm_cap.cdt_node, vm_cap.cdt_gen, owner)
                .map_err(VmmError::CapSpace)?;
        // Registry capacity first: a failed alloc after provisioning would
        // consume an ASID with no object to retire it.
        if !self.vcpus.iter().any(|s| s.object.is_none()) {
            return Err(VmmError::RegistryFull("vcpu table"));
        }
        let backend_state = {
            let vm = self.vm_object_mut(vm_id).ok_or(VmmError::VmNotFound)?;
            vm::provision_vcpu_state(vm)?
        };
        let vcpu_handle = self.alloc_vcpu(VcpuObject {
            vm_id,
            table_slot,
            latch: Mutex::new(VcpuLatch::new()),
            last_cpu: None,
            ever_entered: false,
            staged_msr_intercepts: heapless::Vec::new(),
            staged_io_intercepts: heapless::Vec::new(),
            staged_inject: None,
            pause_pending: false,
            backend_state,
        })?;
        let vcpu_id = vcpu_handle.id;

        // A-19-4 (§3.8): the first Vcpu cap never exceeds the Vm cap's
        // rights.
        let mut vcpu_cap = Capability::for_object(
            CapType::Vcpu,
            created_cap_rights(CapType::Vcpu, vm_cap.rights),
            vcpu_handle,
        );
        vcpu_cap.cdt_node = cdt_node;
        vcpu_cap.cdt_gen = cdt_gen;
        if let Err(err) = self
            .insert_cap_slot(
                dest_cnode_cap.object_ref,
                dest_slot,
                vcpu_cap,
                root_cnode_id,
            )
            .map_err(VmmError::CapSpace)
        {
            // Roll back the registry slot — the dropped object frees any
            // provisioned pages via Drop.
            self.vcpus[(vcpu_id - 1) as usize].object = None;
            return Err(err);
        }
        self.vms[(vm_id - 1) as usize]
            .object
            .as_mut()
            .expect("vm object resolved above")
            .vcpu_table[table_slot] = Some(vcpu_id);
        Ok(table_slot as u64)
    }

    /// `SYS_VM_DERIVE_GMEM` — §1.4: installs the `Vm`'s `GuestMemory` cap
    /// as a CDT child of the `Vm` cap's node (the §9.8 ancestry invariant
    /// by construction). Requires `GRANT` on the `Vm` cap — deriving a
    /// cap is delegation, consistent with every other derive path.
    pub(crate) fn vm_derive_gmem(
        &mut self,
        root_cnode_id: u64,
        vm_cptr: u64,
        dest_cnode_cptr: u64,
        dest_slot: usize,
    ) -> Result<(), VmmError> {
        let vm_cap = self
            .lookup_slot_cap(root_cnode_id, vm_cptr)
            .ok_or(VmmError::VmNotFound)?;
        if vm_cap.cap_type != CapType::Vm || !vm_cap.has_right(CapRights::GRANT) {
            return Err(VmmError::CapSpace("vm capability missing GRANT right"));
        }
        Self::require_valid_cdt(&vm_cap)?;
        let dest_cnode_cap = self
            .resolve_dest_cnode(root_cnode_id, dest_cnode_cptr)
            .map_err(VmmError::CapSpace)?;
        self.destination_slot_is_empty(dest_cnode_cap.object_ref, dest_slot)
            .map_err(VmmError::CapSpace)?;

        let gmem_id = self
            .vm_object(vm_cap.object_ref)
            .ok_or(VmmError::VmNotFound)?
            .gmem_id;
        if self.gmem_object(gmem_id).is_none() {
            return Err(VmmError::GmemNotFound);
        }

        let owner = self
            .cdt_principal(root_cnode_id)
            .map_err(VmmError::CapSpace)?;
        let (cdt_node, cdt_gen) =
            Self::derive_cdt_node(vm_cap.cdt_node, vm_cap.cdt_gen, owner)
                .map_err(VmmError::CapSpace)?;
        let gmem_gen = Self::slot(&self.gmems, gmem_id)
            .map(|s| s.generation)
            .unwrap_or(GEN_NONE);
        // A-19-4 (§3.8): the derived GuestMemory cap never exceeds the
        // Vm cap's rights.
        let mut gmem_cap = Capability::for_object(
            CapType::GuestMemory,
            created_cap_rights(CapType::GuestMemory, vm_cap.rights),
            ObjectHandle {
                id: gmem_id,
                generation: gmem_gen,
            },
        );
        gmem_cap.cdt_node = cdt_node;
        gmem_cap.cdt_gen = cdt_gen;
        self.insert_cap_slot(dest_cnode_cap.object_ref, dest_slot, gmem_cap, root_cnode_id)
            .map_err(VmmError::CapSpace)
    }

    /// `SYS_GMEM_MAP` — §2.3: map one 4 KiB `Frame` backing page into the
    /// guest-physical address space. Requires `WRITE` on both the
    /// `GuestMemory` cap and the backing `Frame` cap (policy-note
    /// double-check). The root pointer (EPTP/N_CR3) is written at run time.
    pub(crate) fn gmem_map(
        &mut self,
        root_cnode_id: u64,
        gmem_cptr: u64,
        frame_cptr: u64,
        gpa: u64,
        perms: u8,
    ) -> Result<(), VmmError> {
        let gmem_cap = self
            .lookup_slot_cap(root_cnode_id, gmem_cptr)
            .ok_or(VmmError::GmemNotFound)?;
        if gmem_cap.cap_type != CapType::GuestMemory || !gmem_cap.has_right(CapRights::WRITE) {
            return Err(VmmError::CapSpace("guest-memory cap missing WRITE"));
        }
        Self::require_valid_cdt(&gmem_cap)?;

        let frame_cap = self
            .lookup_slot_cap(root_cnode_id, frame_cptr)
            .ok_or(VmmError::CapSpace("frame cap not found"))?;
        if frame_cap.cap_type != CapType::Frame || !frame_cap.has_right(CapRights::WRITE) {
            return Err(VmmError::CapSpace("frame cap missing WRITE"));
        }
        Self::require_valid_cdt(&frame_cap)?;

        let frame = self
            .frame_object(frame_cap.object_ref)
            .ok_or(VmmError::CapSpace("frame object not found"))?;
        if frame.size_bits() != crate::syscall::FRAME_OBJECT_SIZE_BITS_4K {
            return Err(VmmError::InvalidArgument("frame size must be 4 KiB"));
        }
        let hpa = frame.phys_base();
        let frame_ref = frame_cap.object_ref;

        let gmem = self
            .gmem_object_mut(gmem_cap.object_ref)
            .ok_or(VmmError::GmemNotFound)?;
        gmem.map_4k(gpa, hpa, frame_ref, perms)
    }

    /// `SYS_GMEM_UNMAP` — §2.3: remove a 4 KiB guest-physical mapping.
    pub(crate) fn gmem_unmap(
        &mut self,
        root_cnode_id: u64,
        gmem_cptr: u64,
        gpa: u64,
    ) -> Result<(), VmmError> {
        let gmem_cap = self
            .lookup_slot_cap(root_cnode_id, gmem_cptr)
            .ok_or(VmmError::GmemNotFound)?;
        if gmem_cap.cap_type != CapType::GuestMemory || !gmem_cap.has_right(CapRights::WRITE) {
            return Err(VmmError::CapSpace("guest-memory cap missing WRITE"));
        }
        Self::require_valid_cdt(&gmem_cap)?;

        let gmem = self
            .gmem_object_mut(gmem_cap.object_ref)
            .ok_or(VmmError::GmemNotFound)?;
        gmem.unmap_4k(gpa)
    }

    /// `SYS_VM_INJECT_INTERRUPT` — §2.4: deliver a virtual interrupt to the
    /// `Vm` (applied to each vCPU's backend control state). Requires `WRITE`
    /// on the `Vm` cap.
    pub(crate) fn vm_inject_interrupt(
        &mut self,
        root_cnode_id: u64,
        vm_cptr: u64,
        vector: u8,
    ) -> Result<(), VmmError> {
        let vm_cap = self
            .lookup_slot_cap(root_cnode_id, vm_cptr)
            .ok_or(VmmError::VmNotFound)?;
        if vm_cap.cap_type != CapType::Vm || !vm_cap.has_right(CapRights::WRITE) {
            return Err(VmmError::CapSpace("vm cap missing WRITE"));
        }
        Self::require_valid_cdt(&vm_cap)?;

        let vm_id = vm_cap.object_ref;
        {
            let vm = self.vm_object_mut(vm_id).ok_or(VmmError::VmNotFound)?;
            vm.inject_interrupt(vector)?;
        }

        for slot in 0..vm::MAX_VCPUS_PER_VM {
            if let Some(vcpu_id) = self.vm_object(vm_id).and_then(|vm| vm.vcpu_table[slot]) {
                if let Some(vcpu) = self.vcpu_object_mut(vcpu_id) {
                    vm::VmObject::inject_interrupt_vcpu(vcpu, vector)?;
                }
            }
        }
        Ok(())
    }

    /// `SYS_VM_SET_MSR_INTERCEPT` — §2.1: configure MSR interception.
    pub(crate) fn vm_set_msr_intercept(
        &mut self,
        root_cnode_id: u64,
        vm_cptr: u64,
        msr: u32,
        flags: u8,
    ) -> Result<(), VmmError> {
        let vm_cap = self
            .lookup_slot_cap(root_cnode_id, vm_cptr)
            .ok_or(VmmError::VmNotFound)?;
        if vm_cap.cap_type != CapType::Vm || !vm_cap.has_right(CapRights::WRITE) {
            return Err(VmmError::CapSpace("vm cap missing WRITE"));
        }
        Self::require_valid_cdt(&vm_cap)?;

        let vm = self
            .vm_object_mut(vm_cap.object_ref)
            .ok_or(VmmError::VmNotFound)?;
        vm.set_msr_intercept(msr, flags)
    }

    /// `SYS_VM_SET_IO_INTERCEPT` — §2.1: configure I/O port interception.
    pub(crate) fn vm_set_io_intercept(
        &mut self,
        root_cnode_id: u64,
        vm_cptr: u64,
        port: u16,
        flags: u8,
    ) -> Result<(), VmmError> {
        let vm_cap = self
            .lookup_slot_cap(root_cnode_id, vm_cptr)
            .ok_or(VmmError::VmNotFound)?;
        if vm_cap.cap_type != CapType::Vm || !vm_cap.has_right(CapRights::WRITE) {
            return Err(VmmError::CapSpace("vm cap missing WRITE"));
        }
        Self::require_valid_cdt(&vm_cap)?;

        let vm = self
            .vm_object_mut(vm_cap.object_ref)
            .ok_or(VmmError::VmNotFound)?;
        vm.set_io_intercept(port, flags)
    }

    /// §9.4 `SYS_VCPU_RUN` — resolve the `Vcpu` cap and return stable
    /// object pointers.  `CAP_SPACE` remains held by the caller; the caller
    /// must drop it before invoking `VcpuObject::run`.
    pub(crate) fn vcpu_run_prepare(
        &mut self,
        root_cnode_id: u64,
        vcpu_cptr: u64,
        active: &mut vm::ActiveVcpuGuard,
    ) -> Result<vm::VcpuRunContext, VmmError> {
        let vcpu_cap = self
            .lookup_slot_cap(root_cnode_id, vcpu_cptr)
            .ok_or(VmmError::VcpuNotFound)?;
        if vcpu_cap.cap_type != CapType::Vcpu || !vcpu_cap.has_right(CapRights::WRITE) {
            return Err(VmmError::CapSpace("vcpu cap missing WRITE"));
        }
        Self::require_valid_cdt(&vcpu_cap)?;

        let vcpu_id = vcpu_cap.object_ref;
        let vcpu = self.vcpu_object(vcpu_id).ok_or(VmmError::VcpuNotFound)?;
        let vm_id = vcpu.vm_id;
        let vm = self.vm_object(vm_id).ok_or(VmmError::VmNotFound)?;
        let gmem = self.gmem_object(vm.gmem_id).ok_or(VmmError::GmemNotFound)?;

        // Update the runner marker from the "entering" sentinel to the real
        // vCPU object id.  `delete_thread` refuses while this marker is set.
        active.set(vcpu_id);

        Ok(vm::VcpuRunContext {
            vcpu: vcpu as *const _ as *mut _,
            vm: vm as *const _ as *mut _,
            gmem: gmem as *const _ as *mut _,
        })
    }

    /// `SYS_VCPU_PAUSE` — §9.4: set the vCPU pause marker and, for SVM,
    /// arm the HLT intercept.  Requires `WRITE` on the `Vcpu` cap.
    pub(crate) fn vcpu_pause(
        &mut self,
        root_cnode_id: u64,
        vcpu_cptr: u64,
    ) -> Result<(), VmmError> {
        let vcpu_cap = self
            .lookup_slot_cap(root_cnode_id, vcpu_cptr)
            .ok_or(VmmError::VcpuNotFound)?;
        if vcpu_cap.cap_type != CapType::Vcpu || !vcpu_cap.has_right(CapRights::WRITE) {
            return Err(VmmError::CapSpace("vcpu cap missing WRITE"));
        }
        Self::require_valid_cdt(&vcpu_cap)?;

        let vcpu = self
            .vcpu_object_mut(vcpu_cap.object_ref)
            .ok_or(VmmError::VcpuNotFound)?;
        // Lock order: `CAP_SPACE` → vCPU latch.  Take the raw object pointer
        // first, then lock the latch via that pointer so the vCPU object is
        // not borrowed both ways at once.
        let vcpu_ptr = vcpu as *mut VcpuObject;
        let latch_ptr = unsafe { core::ptr::addr_of!((*vcpu_ptr).latch) };
        let latch = unsafe { &*latch_ptr }.lock();
        if latch.dying {
            return Err(VmmError::VcpuDying);
        }
        unsafe { vm::VcpuObject::pause(vcpu_ptr) }
    }

    fn move_cap_between_slots(
        &mut self,
        root_cnode_id: u64,
        source_cptr: u64,
        dest_cnode_cptr: u64,
        dest_slot: usize,
    ) -> Result<(), &'static str> {
        let source_slot = usize::try_from(source_cptr).map_err(|_| "invalid source cptr")?;
        let cap = {
            let Some(root_cnode) = self.cnode(root_cnode_id) else {
                return Err("invalid root CNode object");
            };
            if source_slot >= root_cnode.num_slots() {
                return Err("source slot out of range");
            }
            let Some(cap) = root_cnode.get(source_slot) else {
                return Err("source slot is empty");
            };
            if cap.cap_type == CapType::Null {
                return Err("source capability is null");
            }
            // G-2/SEC-15 (lanes 14+15, independent finds): the raw
            // `cnode.get` above bypasses `lookup_slot_cap`'s liveness
            // gate — refuse to relocate a cap whose registry object is
            // gone or whose CDT edge is invalid-but-unswept. Moving it
            // would park dead authority in a fresh slot (inert, but
            // masking the dead slot's reclamation). Fail closed, same
            // gate COPY/MINT sources resolve through.
            if !self.cap_names_live_object(&cap) || !Self::cap_edge_valid(&cap) {
                return Err("source capability is stale (dead object or revoked edge)");
            }
            cap
        };

        let dest_cnode_cap = self.resolve_dest_cnode(root_cnode_id, dest_cnode_cptr)?;
        let dest_cnode_id = dest_cnode_cap.object_ref;

        {
            let Some(dest_cnode) = self.cnode(dest_cnode_id) else {
                return Err("invalid destination CNode object");
            };
            if dest_slot >= dest_cnode.num_slots() {
                return Err("destination slot out of range");
            }
            if dest_cnode.get(dest_slot).is_some() {
                return Err("destination slot already occupied");
            }
        }

        // F-L14-3 (lane-14 sec-capiso): the deposit runs through the
        // `insert_cap_slot` funnel BEFORE the source slot is cleared, so
        // its tripwires — the Vm-family/DmaDomain EXECUTE ban, the
        // generation-stamp assert, and `ensure_root_cdt_node` edge
        // stamping — apply to moves exactly as to every other slot
        // write. A funnel refusal here leaves the source cap untouched:
        // a failed move never loses authority (fail-closed). The
        // previous raw `CNode::insert` was a funnel bypass — an
        // "unreachable" illegal state (a rights-poisoned cap can only
        // exist via a bypass) would have been propagated instead of
        // refused.
        let source_had_edge = cap.cdt_node != CDT_NODE_NONE;
        self.insert_cap_slot(dest_cnode_id, dest_slot, cap, root_cnode_id)?;

        // The source slot was proven occupied under this same CAP_SPACE
        // hold, so removal cannot fail. If it ever did, roll the deposit
        // back — two live copies of the same authority would be
        // amplification, not a move — and free the root edge the funnel
        // may have stamped so the impossible path leaks nothing.
        if self
            .cnode_mut(root_cnode_id)
            .and_then(|cn| cn.remove(source_slot))
            .is_none()
        {
            if let Some(dest_cnode) = self.cnode_mut(dest_cnode_id) {
                if let Some(inserted) = dest_cnode.remove(dest_slot) {
                    if !source_had_edge && inserted.cdt_node != CDT_NODE_NONE {
                        CDT.lock().revoke(inserted.cdt_node);
                    }
                }
            }
            return Err("failed to remove source capability");
        }
        Ok(())
    }

    /// Compute the first four (start, end) I/O port ranges encoded in all
    /// IoPort capabilities present in the given CNode. Used to rebuild a
    /// thread's `allowed_io_ranges` after an IoPort cap is revoked.
    pub(crate) fn ioport_ranges_for_root(&self, root_cnode_id: u64) -> [(u16, u16); 4] {
        let mut ranges = [(0, 0); 4];
        if let Some(cnode) = self.cnode(root_cnode_id) {
            for slot_idx in 0..cnode.num_slots() {
                if let Some(cap) = cnode.get(slot_idx) {
                    if cap.cap_type == CapType::IoPort {
                        let start = (cap.object_ref & 0xFFFF) as u16;
                        let end = ((cap.object_ref >> 16) & 0xFFFF) as u16;
                        for i in 0..4 {
                            if ranges[i] == (0, 0) {
                                ranges[i] = (start, end);
                                break;
                            }
                        }
                    }
                }
            }
        }
        ranges
    }

    /// Returns `(removed_ioport, retained)`: the IoPort flag drives the
    /// syscall's range recompute; `retained` is Phase B's kept-object count
    /// feeding A-19-5 (`SYS_ERR_RECLAIM_RETAINED`) — success-with-
    /// information, the authority is gone either way.
    pub(crate) fn revoke_cap_in_slot(
        &mut self,
        root_cnode_id: u64,
        target_cptr: u64,
    ) -> Result<(bool, usize), &'static str> {
        self.revoke_cap_in_slot_audited(root_cnode_id, target_cptr, &mut None)
    }

    /// `revoke_cap_in_slot` plus the F-10 out-param: set to `Some` exactly
    /// when the revoke is refused with
    /// [`F10_ERR_SUBTREE_REVOKE_NEEDS_REVOKE`] (subtree revoke without
    /// REVOKE, option b).
    pub(crate) fn revoke_cap_in_slot_audited(
        &mut self,
        root_cnode_id: u64,
        target_cptr: u64,
        audit: &mut Option<RevokeAudit>,
    ) -> Result<(bool, usize), &'static str> {
        let target_slot = usize::try_from(target_cptr).map_err(|_| "invalid target cptr")?;
        let (cdt_node, cdt_gen, target_cap) = {
            let Some(root_cnode) = self.cnode(root_cnode_id) else {
                return Err("invalid root CNode object");
            };
            if target_slot >= root_cnode.num_slots() {
                return Err("target slot out of range");
            }
            let Some(cap) = root_cnode.get(target_slot) else {
                return Err("target slot is empty");
            };
            if cap.cdt_node == CDT_NODE_NONE {
                return Err("target capability has no CDT node");
            }
            (cap.cdt_node, cap.cdt_gen, cap.clone())
        };

        // One guard across revoke AND the sweep: revoke frees node ids onto
        // the CDT free list immediately, so a lock gap here would let a
        // concurrent derive() reallocate a just-freed id and make a stale
        // capability's is_valid() true again — it would survive the sweep
        // and alias the new derivation's node. All CDT mutations hold
        // CAP_SPACE (which our caller holds), but this single guard makes
        // the revoke+sweep atomic structurally instead of by convention.
        // R-19-1: the target edge is checked generation-exact, so a stale
        // cap cannot revoke a recycled node id that now belongs to someone
        // else.
        let mut cdt = CDT.lock();
        if !cdt.is_valid_at(cdt_node, cdt_gen) {
            return Err("target capability has invalid CDT node");
        }
        // F-10 option (b): a SUBTREE revoke (target has live descendants)
        // requires REVOKE on the target; a leaf delete does not. Refused
        // BEFORE `cdt.revoke` — nothing is revoked, swept or reclaimed.
        // Logged by the free fn after CAP_SPACE drops.
        F10_REVOKE_CHECKED.fetch_add(1, Ordering::Relaxed);
        let live_children = cdt.live_child_count(cdt_node);
        if f10_subtree_revoke_refused(&target_cap, live_children) {
            F10_WOULD_REFUSE.fetch_add(1, Ordering::Relaxed);
            *audit = Some(RevokeAudit {
                root_cnode: root_cnode_id,
                slot: target_cptr,
                cap_type: target_cap.cap_type,
                rights: target_cap.rights.bits(),
                badge: target_cap.badge,
                cdt_depth: u32::try_from(cdt.depth(cdt_node)).unwrap_or(u32::MAX),
                live_children: u32::try_from(live_children).unwrap_or(u32::MAX),
            });
            return Err(F10_ERR_SUBTREE_REVOKE_NEEDS_REVOKE);
        }
        // F-10 sweep: sampled BEFORE `cdt.revoke`, which raises the flag
        // itself while the slots of the set it frees are still occupied.
        let stale_before = super::cnode::cdt_slot_index_stale();
        cdt.revoke(cdt_node);

        // R-19-3 §3.3: the sweep collects every cap it removes as a reclaim
        // candidate, bounded at 256. Overflow truncates and NEVER fails the
        // revoke — the orphan sweep (§3.7) collects the remainder; a
        // bookkeeping vector must not veto authority removal.
        //
        // F-10 (sweep half): the slots to clear are found through the
        // CNode-pool reverse index (`cnode::cdt_slot_index_*`) for exactly
        // the node set `cdt.revoke` just freed — O(subtree + registry
        // CNodes) instead of O(every slot of every CNode) under the global
        // lock. Same removals, same candidate ORDER (registry order, then
        // slot order), same per-cap bookkeeping (`revoke_sweep_take`).
        // Whenever the index cannot answer exactly (a node held by two
        // slots, an unknown slot, or a dead-edge cap possibly sitting
        // outside the set — the stale flag) the original full sweep runs
        // instead, so the result is identical either way.
        let mut sweep = RevokeSweep::new(root_cnode_id);
        if !stale_before && !f10_force_full_sweep() && self.revoke_sweep_indexed(&cdt, &mut sweep) {
            F10_SWEEP_INDEXED.fetch_add(1, Ordering::Relaxed);
        } else {
            self.revoke_sweep_full(&cdt, &mut sweep);
            F10_SWEEP_FULL.fetch_add(1, Ordering::Relaxed);
        }
        // Either sweep left no dead-edge cap in any registry CNode: the
        // full one by construction, the indexed one because the flag was
        // down before this revoke and every node it freed was cleared.
        super::cnode::cdt_slot_index_set_stale(false);
        drop(cdt);
        let RevokeSweep {
            removed_ioport,
            omitted,
            candidates,
            ..
        } = sweep;

        // R-19-3 §3.6: the reclaim pass runs AFTER the CDT guard is
        // dropped (the pass takes CDT internally and takes vCPU latches;
        // lock order is CAP_SPACE → CDT and CAP_SPACE → latch, never
        // CDT → latch). Phase A (authority removal) is done and
        // unconditional; Phase B (reclamation) is best-effort — an object
        // that is not teardown-eligible is retained, not an error.
        // A-19-5 (ruling 10): `retained` counts every Phase-B omission
        // and failure — truncated candidates, a refuse-mode reclaim-pass
        // error, helper refusals (accounted inside the pass). Revoke-mode
        // `reclaim_pass` is infallible at the interface: an internal `Err`
        // folds into `retained += candidates.len()` and flags orphan work —
        // never a silent zero.
        let mut retained = omitted;
        if !candidates.is_empty() {
            let tree: heapless::Vec<u64, 64> = heapless::Vec::new();
            match self.reclaim_pass(ReclaimScope {
                candidates: &candidates,
                tree: &tree,
                retain_referenced_root: false,
            }) {
                Ok(report) => {
                    retained += report.retained;
                }
                Err(_) => {
                    retained += candidates.len();
                    mark_orphan_work();
                }
            }
        }

        Ok((removed_ioport, retained))
    }

    /// F-10: per-cap bookkeeping of the revoke sweep, shared verbatim by
    /// the indexed and the full sweep so both produce the same
    /// `(removed_ioport, omitted, candidates)` for the same removals.
    /// `slot_cap` was just removed from its slot.
    fn revoke_sweep_take(sweep: &mut RevokeSweep, slot_cap: Capability) {
        if slot_cap.cap_type == CapType::IoPort {
            sweep.removed_ioport = true;
        }
        // §3.11.2: the caller's own root CNode is never a
        // reclaim candidate — the revoke of its self-cap
        // stands, but the object is refused to reclaim
        // (the current thread still runs under it).
        if slot_cap.cap_type == CapType::CNode && slot_cap.object_ref == sweep.root_cnode_id {
            return;
        }
        // REV-03/REV-09 (ruling 10): a truncated candidate
        // is real deferred work — counted retained and
        // flagged for the generic sweep, never silent.
        if sweep
            .candidates
            .push((
                slot_cap.cap_type,
                ObjectHandle {
                    id: slot_cap.object_ref,
                    generation: slot_cap.object_gen,
                },
            ))
            .is_err()
        {
            sweep.omitted += 1;
            mark_orphan_work();
        }
    }

    /// F-10: the original O(all CNode slots) sweep — every slot of every
    /// registry CNode whose cap carries a dead CDT edge is removed. The
    /// reference semantics; the fallback whenever the index cannot answer.
    fn revoke_sweep_full(&mut self, cdt: &CapDerivationTree, sweep: &mut RevokeSweep) {
        for cnode_slot in self.cnodes.iter_mut() {
            let Some(cnode) = cnode_slot.object.as_mut() else {
                continue;
            };
            for slot_idx in 0..cnode.num_slots() {
                if let Some(slot_cap) = cnode.get(slot_idx) {
                    if slot_cap.cdt_node != CDT_NODE_NONE
                        && !cdt.is_valid_at(slot_cap.cdt_node, slot_cap.cdt_gen)
                    {
                        cnode.remove(slot_idx);
                        Self::revoke_sweep_take(sweep, slot_cap);
                    }
                }
            }
        }
    }

    /// F-10: the indexed sweep — only the slots holding a node the last
    /// `cdt.revoke` freed. Returns `false` WITHOUT touching any slot when
    /// the reverse index cannot answer exactly; the caller then runs
    /// [`Self::revoke_sweep_full`]. Slots are visited in the full sweep's
    /// order (registry index, then slot index) so the bounded candidate
    /// list — and its truncation — is identical. A held slot in a CNode
    /// outside the registry is skipped, exactly as the full sweep (which
    /// only walks the registry) skips it.
    ///
    /// Cost: O(k) index lookups + O(R log R) for the R ≤ 256 registry
    /// CNodes + O(k log k) sort, k = freed nodes — independent of how
    /// many slots exist.
    fn revoke_sweep_indexed(&mut self, cdt: &CapDerivationTree, sweep: &mut RevokeSweep) -> bool {
        let revoked = cdt.last_revoked();
        if revoked.is_empty() {
            return true;
        }
        let mut guard = F10_SWEEP_SCRATCH.lock();
        let scratch = &mut *guard;
        let Some(held) = super::cnode::cdt_slot_index_collect(revoked, &mut scratch.pool_slots)
        else {
            return false;
        };
        if held == 0 {
            return true;
        }
        let mut ranges = 0usize;
        for (ord, reg) in self.cnodes.iter().enumerate() {
            if let Some(cnode) = reg.object.as_ref() {
                scratch.ranges[ranges] = (
                    cnode.pool_index() as u32,
                    cnode.num_slots() as u32,
                    ord as u32,
                );
                ranges += 1;
            }
        }
        let ranges = &mut scratch.ranges[..ranges];
        ranges.sort_unstable_by_key(|r| r.0);
        let mut keys = 0usize;
        for &at in &scratch.pool_slots[..held] {
            let pos = ranges.partition_point(|r| r.0 <= at);
            if pos == 0 {
                continue;
            }
            let (start, len, ord) = ranges[pos - 1];
            let offset = at - start;
            if offset >= len {
                continue;
            }
            scratch.keys[keys] = (u64::from(ord) << 32) | u64::from(offset);
            keys += 1;
        }
        let keys = &mut scratch.keys[..keys];
        keys.sort_unstable();
        for &key in keys.iter() {
            let ord = (key >> 32) as usize;
            let slot_idx = (key & 0xFFFF_FFFF) as usize;
            let Some(cnode) = self.cnodes[ord].object.as_mut() else {
                continue;
            };
            if let Some(slot_cap) = cnode.get(slot_idx) {
                if slot_cap.cdt_node != CDT_NODE_NONE
                    && !cdt.is_valid_at(slot_cap.cdt_node, slot_cap.cdt_gen)
                {
                    cnode.remove(slot_idx);
                    Self::revoke_sweep_take(sweep, slot_cap);
                }
            }
        }
        true
    }

    /// LANE-09 spawn-pool cycle reset (`SYS_UNTYPED_RESET`).
    ///
    /// Zero the watermark of the Untyped object `cptr` names — the
    /// honest complement of the monotonic bump allocator: carved bytes
    /// only return when the WHOLE pool is provably child-free. The cap
    /// itself is never removed (contrast `revoke_cap_in_slot`, which
    /// kills the target edge and would orphan the pool authority).
    ///
    /// Gate: EVERY registry slot still stamped `ParentRef::Untyped`
    /// for this exact `(id, generation)` must be empty. A live spawn
    /// generation (or a retained reclaim residual the orphan sweep has
    /// not collected yet) keeps `has_live_child_with_parent` true —
    /// `Ok(false)`, the caller's `SYS_ERR_UNTYPED_BUSY`, and the pool
    /// keeps draining honestly instead of aliasing a live object's
    /// physical range onto a fresh carve. The check is atomic with the
    /// reset under `CAP_SPACE`: a `retype` racing in from another hold
    /// either lands first (its child keeps us busy) or sees the zeroed
    /// watermark — never both.
    ///
    /// `Ok(true)` = reset performed. `Err` = cap resolution failure
    /// (the syscall maps it to `u64::MAX`).
    pub(crate) fn untyped_pool_reset(
        &mut self,
        root_cnode_id: u64,
        cptr: u64,
    ) -> Result<bool, &'static str> {
        let cap = self
            .lookup_slot_cap(root_cnode_id, cptr)
            .ok_or("invalid capability pointer")?;
        if cap.cap_type != CapType::Untyped {
            return Err("capability is not an Untyped");
        }
        if !cap.has_right(CapRights::WRITE) {
            return Err("untyped reset requires WRITE right");
        }
        if !self.cap_usable(&cap) {
            return Err("untyped capability is dead or recycled");
        }
        let obj_id = cap.object_ref;
        let Some(slot) = Self::slot(&self.untypeds, obj_id) else {
            return Err("untyped object is dead");
        };
        if slot.object.is_none() {
            return Err("untyped object is dead");
        }
        // The parent stamp carved children carry (retype_into_slot
        // records the untyped's slot generation at carve time — the
        // live generation is stable while the object lives, so this is
        // generation-exact).
        let parent_ref = ParentRef::Untyped {
            index: obj_id as u16,
            generation: slot.generation,
        };
        // Collect capless descendants first: a busy verdict must mean
        // "still referenced / still pinned", never "deletable garbage
        // nobody swept". Ordering inside makes freed-CNode caps die
        // before the frames they named are probed.
        self.reclaim_untyped_children(parent_ref);
        if self.has_live_child_with_parent(parent_ref) {
            // LANE-09 diagnostics: name the registry classes still
            // pinning the pool — bounded at 4 lines so a permanently
            // pinned residual cannot spam serial on every retry.
            static RESET_BUSY_LOGGED: core::sync::atomic::AtomicUsize =
                core::sync::atomic::AtomicUsize::new(0);
            if RESET_BUSY_LOGGED.fetch_add(1, Ordering::Relaxed) < 4 {
                crate::serial_println!(
                    "[CAP] untyped reset busy: cnodes={} untypeds={} endpoints={} notifications={} tcbs={} frames={} vms={} vcpus={} gmems={} dma={}",
                    self.cnodes.iter().filter(|s| s.has_parent(parent_ref)).count(),
                    self.untypeds.iter().filter(|s| s.has_parent(parent_ref)).count(),
                    self.endpoints.iter().filter(|s| s.has_parent(parent_ref)).count(),
                    self.notifications.iter().filter(|s| s.has_parent(parent_ref)).count(),
                    self.tcbs.iter().filter(|s| s.has_parent(parent_ref)).count(),
                    self.frames.iter().filter(|s| s.has_parent(parent_ref)).count(),
                    self.vms.iter().filter(|s| s.has_parent(parent_ref)).count(),
                    self.vcpus.iter().filter(|s| s.has_parent(parent_ref)).count(),
                    self.gmems.iter().filter(|s| s.has_parent(parent_ref)).count(),
                    self.dma_domains.iter().filter(|s| s.has_parent(parent_ref)).count(),
                );
                // LANE-09 diagnosis: what pins the FIRST surviving frame —
                // how many mapping records it still carries and whether
                // each record's owner root is still a registered live
                // VSpace (a dead owner means drop_dead_vspace_records
                // never ran — the pending-exit reaper hasn't landed).
                if let Some((fid, _)) = self
                    .frames
                    .iter()
                    .enumerate()
                    .find(|(_, s)| s.has_parent(parent_ref))
                {
                    if let Some(frame) = self.frame_object(fid as u64 + 1) {
                        let mut nmap = 0usize;
                        let mut first_root = crate::mm::address::PhysAddr::ZERO;
                        let mut first_vaddr = 0u64;
                        for m in frame.mappings().iter().flatten() {
                            nmap += 1;
                            if nmap == 1 {
                                first_root = m.vspace_root;
                                first_vaddr = m.user_vaddr;
                            }
                        }
                        crate::serial_println!(
                            "[CAP]   frame#{} phys={:#x} mappings={} first: root={:#x} vaddr={:#x} registered={} orphan_flag={} pending={}",
                            fid,
                            frame.phys_base().as_u64(),
                            nmap,
                            first_root.as_u64(),
                            first_vaddr,
                            crate::mm::vmm::vspace_is_registered(first_root),
                            ORPHAN_STATE.load(Ordering::Acquire) & 1,
                            PENDING_RECLAIM.lock().len(),
                        );
                        // LANE-09 diagnosis: locate caps naming this
                        // frame — a live reference keeps the orphan sweep
                        // skipping it (never marked) and the reset gate
                        // busy. Report which cnode/slot holds it.
                        let frame_id = fid as u64 + 1;
                        let cdt = CDT.lock();
                        let mut loc: Option<(usize, usize)> = None;
                        for (cid, cslot) in self.cnodes.iter().enumerate() {
                            let Some(cnode) = cslot.object.as_ref() else { continue };
                            for i in 0..cnode.num_slots() {
                                if let Some(cap) = cnode.get(i) {
                                    if cap.cap_type == CapType::Frame
                                        && cap.object_ref == frame_id
                                    {
                                        let live = self.cap_names_live_object(&cap)
                                            && Self::cap_edge_valid_with(&cap, &cdt);
                                        crate::serial_println!(
                                            "[CAP]   frame#{} cap at cnode={} slot={} live={}",
                                            frame_id, cid + 1, i, live,
                                        );
                                        if live { loc = Some((cid + 1, i)); }
                                    }
                                }
                            }
                        }
                        crate::serial_println!("[CAP]   frame#{} live-cap: {:?}", frame_id, loc);
                    }
                }
            }
            return Ok(false);
        }
        if let Some(untyped) = self.untyped_mut(obj_id) {
            untyped.reset();
        }
        Ok(true)
    }

    /// Atomically derive and deposit up to three IPC capabilities.
    ///
    /// All structural, authority, destination, and CDT-capacity checks happen
    /// before any receiver slot becomes visible. SharedFrame is excluded here:
    /// its map/unmap side effects require a separate transaction protocol.
    /// REV-01: `receiver_root` is the exact registry handle of the
    /// receiver's root CNode — a recycled slot is never a deposit target.
    pub(crate) fn deposit_ipc_caps_transactional(
        &mut self,
        receiver_root: ObjectHandle,
        caps: &[Option<Capability>; 3],
        count: usize,
    ) -> Result<([u64; 3], usize), &'static str> {
        let prepared = self.prepare_ipc_deposit(receiver_root, caps, count)?;
        Ok(self.publish_ipc_deposit(prepared))
    }

    /// IPC-CC (cap deposit inside the delivery commit): phase 1 of
    /// [`Self::deposit_ipc_caps_transactional`]. Runs every validation and
    /// derives the CDT children (charged to the receiver), choosing the
    /// receiver slots, but makes NOTHING visible in the receiver CSpace.
    /// The caller must, in the SAME `CAP_SPACE` hold, end it with exactly
    /// one of [`Self::publish_ipc_deposit`] (the delivery committed) or
    /// [`Self::abort_ipc_deposit`] (the delivery was refused — the derived
    /// children are revoked, the sender's caps are untouched, no slot and
    /// no CDT capacity leaks). Between the two the caller may take a
    /// `THREADS` lock to run the delivery commit gate (CAP_SPACE ->
    /// THREADS, the lawful order) but must not take `CAP_SPACE` or `CDT`.
    /// `slots`/`count` are already final, so the commit can write them.
    pub(crate) fn prepare_ipc_deposit(
        &mut self,
        receiver_root: ObjectHandle,
        caps: &[Option<Capability>; 3],
        count: usize,
    ) -> Result<PreparedIpcDeposit, &'static str> {
        if count > caps.len() {
            return Err("too many IPC capabilities");
        }
        if count == 0 {
            return Ok(PreparedIpcDeposit {
                receiver_root,
                derived: [None, None, None],
                slots: [0; 3],
                count: 0,
            });
        }

        #[cfg(feature = "r01b-runtime-ipc")]
        if super::ipc_test::take(super::ipc_test::BEFORE_VALIDATE) {
            return Err("R0.1B.3 injected failure before IPC validation");
        }

        if !self.slot_matches_handle(CapType::CNode, receiver_root) {
            return Err("receiver CSpace root is dead or recycled");
        }
        let receiver = self
            .cnode(receiver_root.id)
            .ok_or("invalid receiver root CNode")?;
        let mut slots = [0u64; 3];
        let mut next_slot = 16usize;
        for index in 0..count {
            let cap = caps[index]
                .as_ref()
                .ok_or("missing IPC capability during transfer")?;
            if cap.cap_type == CapType::Null {
                return Err("null IPC capability during transfer");
            }
            if !cap.has_right(CapRights::GRANT) {
                return Err("IPC capability missing GRANT right");
            }
            if cap.cap_type == CapType::SharedFrame {
                return Err("SharedFrame IPC transfer requires a separate transaction");
            }
            // F-L14-3 (lane-14 sec-capiso): the commit phase below writes
            // receiver slots with `CNode::insert` directly, so every
            // fallible `insert_cap_slot` check must be mirrored HERE in
            // the validation phase where a refusal still aborts the whole
            // transaction cleanly. This is the funnel's R0.5/A16-D-4
            // tripwire — without it a rights-poisoned Vm-family or
            // DmaDomain cap (constructible only via a funnel bypass, but
            // fail-closed means assuming one exists) would be propagated
            // by IPC instead of refused.
            if (cap.cap_type.is_vm_family() || cap.cap_type.is_dma_domain())
                && cap.has_right(CapRights::EXECUTE)
            {
                return Err("EXECUTE is never legal on Vm-family or DmaDomain capabilities");
            }
            if cap.cap_type == CapType::Frame {
                let owner_root = self
                    .frame_owner_cspace_root(cap.object_ref)
                    .ok_or("invalid frame object in IPC transfer")?;
                // L13-6: full-handle compare — a receiver whose root
                // recycled the dead owner's slot id is a different
                // generation and still needs REVOKE.
                if owner_root != receiver_root && !cap.has_right(CapRights::REVOKE) {
                    return Err("Frame IPC transfer across CSpaces requires REVOKE");
                }
            }

            // R-19-1 (§1.4): the snapshot must name a live instance before
            // the transfer is prepared.
            if !self.cap_names_live_object(cap) {
                return Err("IPC source capability does not name a live object");
            }

            while next_slot < receiver.num_slots() && !receiver.is_empty(next_slot) {
                next_slot += 1;
            }
            if next_slot >= receiver.num_slots() {
                return Err("receiver CSpace has no free IPC capability slot");
            }
            slots[index] = next_slot as u64;
            next_slot += 1;

            #[cfg(feature = "r01b-runtime-ipc")]
            {
                let point = match index {
                    0 => super::ipc_test::AFTER_VALIDATE_FIRST,
                    1 => super::ipc_test::AFTER_VALIDATE_SECOND,
                    _ => super::ipc_test::AFTER_VALIDATE_THIRD,
                };
                if super::ipc_test::take(point) {
                    return Err("R0.1B.3 injected failure after IPC validation");
                }
            }
        }

        // Lane-09: the deposited edges are charged to the RECEIVER — the
        // holder-pays model. The receiver can always reclaim the charge by
        // revoking the deposited caps; charging the sender would let a
        // receiver pin a sender's quota by simply not revoking.
        let deposit_owner = principal_key(receiver_root.id, receiver_root.generation);
        let mut derived_nodes = [(CDT_NODE_NONE, GEN_NONE); 3];
        {
            let mut cdt = CDT.lock();
            #[cfg(feature = "r01b-runtime-ipc")]
            if super::ipc_test::take(super::ipc_test::BEFORE_CDT_PREPARE) {
                return Err("R0.1B.3 injected failure before CDT preparation");
            }
            if cdt.available() < count || cdt.available() > MAX_CDT_NODES {
                return Err("CDT has insufficient capacity for IPC transfer");
            }
            for index in 0..count {
                let cap = caps[index].as_ref().expect("validated IPC cap");
                if cap.cdt_node != CDT_NODE_NONE && !cdt.is_valid_at(cap.cdt_node, cap.cdt_gen) {
                    return Err("IPC source capability has invalid CDT node");
                }
            }
            for index in 0..count {
                let cap = caps[index].as_ref().expect("validated IPC cap");
                let derived = if cap.cdt_node == CDT_NODE_NONE {
                    cdt.create_root(deposit_owner).map_err(|e| e.as_str())
                } else {
                    cdt.derive(cap.cdt_node, deposit_owner)
                        .map_err(|e| e.as_str())
                };
                derived_nodes[index] = match derived {
                    Ok(node) => node,
                    Err(err) => {
                        // L14-2: a mid-prepare failure is reachable now
                        // that `derive` also enforces the delegation-depth
                        // bound — revoke the children already prepared in
                        // this transaction, mirroring the injected-
                        // failure cleanup below. An un-revoked node stays
                        // a live child of the source edge and leaks pool
                        // capacity until the source is revoked.
                        for node in derived_nodes.iter().take(index) {
                            if node.0 != CDT_NODE_NONE {
                                cdt.revoke(node.0);
                            }
                        }
                        return Err(err);
                    }
                };

                #[cfg(feature = "r01b-runtime-ipc")]
                if index == 0 && super::ipc_test::take(super::ipc_test::DURING_CDT_PREPARE) {
                    for node in derived_nodes.iter().take(index + 1) {
                        if node.0 != CDT_NODE_NONE {
                            cdt.revoke(node.0);
                        }
                    }
                    return Err("R0.1B.3 injected failure during CDT preparation");
                }
            }

            #[cfg(feature = "r01b-runtime-ipc")]
            if super::ipc_test::take(super::ipc_test::BEFORE_COMMIT) {
                for node in derived_nodes.iter().take(count) {
                    if node.0 != CDT_NODE_NONE {
                        cdt.revoke(node.0);
                    }
                }
                return Err("R0.1B.3 injected failure before IPC commit");
            }

            // R-19-1 (§1.4): commit-time revalidation is generation-exact.
            // A snapshot whose object was freed and reallocated, or whose
            // edge was revoked and the node id recycled, must not be
            // deposited. The derived children are revoked before returning
            // so the CDT free list stays clean.
            for index in 0..count {
                let cap = caps[index].as_ref().expect("validated IPC cap");
                if !self.cap_names_live_object(cap) || !Self::cap_edge_valid_with(cap, &cdt) {
                    for node in derived_nodes.iter().take(count) {
                        if node.0 != CDT_NODE_NONE {
                            cdt.revoke(node.0);
                        }
                    }
                    return Err("IPC source capability became stale before commit");
                }
            }
        }

        let mut derived: [Option<Capability>; 3] = [None, None, None];
        for index in 0..count {
            let mut child = caps[index].as_ref().expect("validated IPC cap").clone();
            child.cdt_node = derived_nodes[index].0;
            child.cdt_gen = derived_nodes[index].1;
            derived[index] = Some(child);
        }
        Ok(PreparedIpcDeposit {
            receiver_root,
            derived,
            slots,
            count,
        })
    }

    /// IPC-CC: phase 2a — the delivery committed; make the prepared caps
    /// visible in the receiver CSpace. Infallible by construction: every
    /// fallible check ran in [`Self::prepare_ipc_deposit`] and the
    /// receiver CNode cannot change under the same `CAP_SPACE` hold.
    pub(crate) fn publish_ipc_deposit(&mut self, prepared: PreparedIpcDeposit) -> ([u64; 3], usize) {
        let PreparedIpcDeposit {
            receiver_root,
            derived,
            slots,
            count,
        } = prepared;
        if count == 0 {
            return ([0; 3], 0);
        }
        let Some(receiver) = self.cnode_mut(receiver_root.id) else {
            // Unreachable under the prepare hold (the root was proved live
            // and nothing can free it without CAP_SPACE). Fail closed: the
            // children are revoked, nothing is deposited.
            let mut cdt = CDT.lock();
            for cap in derived.iter().take(count).flatten() {
                if cap.cdt_node != CDT_NODE_NONE {
                    cdt.revoke(cap.cdt_node);
                }
            }
            return ([0; 3], 0);
        };
        for (index, derived) in derived.into_iter().take(count).enumerate() {
            let derived = derived.expect("prepared IPC cap");
            // F-L14-3 funnel-equivalence invariant: this raw
            // `CNode::insert` is provably equivalent to routing through
            // `insert_cap_slot`, because every fallible funnel check has
            // already run inside this transaction while failure was
            // still clean:
            //   * CNode validity + slot range + slot emptiness — `slots[]`
            //     was built by scanning verified-empty slots inside
            //     `receiver.num_slots()`, and the receiver cannot change
            //     under this CAP_SPACE hold;
            //   * Vm-family/DmaDomain EXECUTE tripwire — mirrored in the
            //     validation loop above (a refusal aborts before any
            //     deposit);
            //   * generation-stamp assert — subsumed by the stronger,
            //     non-debug `cap_names_live_object` + `cap_edge_valid`
            //     checks at validation AND the generation-exact
            //     commit-time revalidation above;
            //   * `ensure_root_cdt_node` — the edge is stamped explicitly
            //     here from `derived_nodes` (`create_root` when the
            //     source had none), which the funnel would no-op on.
            // Do NOT "fix" this by calling `insert_cap_slot` at commit:
            // a future fallible funnel check would then abort the
            // transaction after earlier caps were already deposited,
            // silently breaking atomicity. Funnel policy changes belong
            // in the validation phase.
            f10_note_inserted_edge(&derived);
            let replaced = receiver.insert(slots[index] as usize, derived);
            debug_assert!(replaced.is_none());
        }
        (slots, count)
    }

    /// IPC-CC: phase 2b — the delivery was refused (e.g. the reply target
    /// timed out first); undo [`Self::prepare_ipc_deposit`]. The derived
    /// children were never visible in any CSpace, so revoking them is
    /// local: the sender keeps its caps, the receiver gets nothing, and
    /// the CDT capacity charged to the receiver is returned.
    pub(crate) fn abort_ipc_deposit(&mut self, prepared: PreparedIpcDeposit) {
        if prepared.count == 0 {
            return;
        }
        let mut cdt = CDT.lock();
        for cap in prepared.derived.iter().take(prepared.count).flatten() {
            if cap.cdt_node != CDT_NODE_NONE {
                cdt.revoke(cap.cdt_node);
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn test_create_cnode(&mut self, radix_bits: u8) -> Result<u64, &'static str> {
        self.alloc_cnode(CNode::new(radix_bits, 0, 0).ok_or("test CNode allocation failed")?)
            .map(|h| h.id)
    }

    /// Lane 14 (sec-capiso) test helper: allocate a *guarded* CNode. No
    /// production path sets guard bits today, but `lookup_slot_cap`
    /// consumes them — this seam lets the host suite pin the guard and
    /// bit-budget behaviour down.
    #[cfg(test)]
    pub(crate) fn test_create_cnode_guarded(
        &mut self,
        radix_bits: u8,
        guard: u64,
        guard_bits: u8,
    ) -> Result<u64, &'static str> {
        self.alloc_cnode(
            CNode::new(radix_bits, guard, guard_bits).ok_or("test CNode allocation failed")?,
        )
        .map(|h| h.id)
    }

    /// R-19-1: `Capability::new` fixtures in host tests name a registry
    /// index directly (e.g. `Endpoint` at `object_ref 0xA1`).  Under the
    /// generation-checked funnel such a cap can resolve only when a live
    /// object occupies the named slot, so materialize a default object for
    /// the trivially constructible object types.  Types without a cheap
    /// default (CNode, Untyped, Tcb, Vm-family, DmaDomain) stay inert —
    /// tests insert those only to exercise rejection paths.
    #[cfg(test)]
    fn test_materialize_object(&mut self, cap: &Capability) {
        if cap.object_ref == 0 || cap.object_gen != GEN_NONE {
            return;
        }
        fn place<T>(slot: &mut RegistrySlot<T>, value: T) {
            if slot.object.is_some() {
                return;
            }
            let Some(next) = slot.generation.checked_add(1) else {
                slot.generation = GEN_RETIRED;
                return;
            };
            if next == GEN_RETIRED {
                return;
            }
            slot.generation = next;
            slot.parent = ParentRef::None;
            slot.object = Some(value);
        }
        let idx = (cap.object_ref - 1) as usize;
        match cap.cap_type {
            CapType::Endpoint => {
                if let Some(slot) = self.endpoints.get_mut(idx) {
                    place(slot, IpcEndpoint::new());
                }
            }
            CapType::Notification => {
                if let Some(slot) = self.notifications.get_mut(idx) {
                    place(slot, crate::ipc::notification::Notification::new());
                }
            }
            CapType::Frame | CapType::IoMem => {
                if let Some(slot) = self.frames.get_mut(idx) {
                    place(
                        slot,
                        FrameObject {
                            phys_base: PhysAddr::new(cap.object_ref << 12),
                            size_bits: crate::syscall::FRAME_OBJECT_SIZE_BITS_4K,
                            owner_cspace_root: OWNER_ROOT_NONE,
                            mappings: [None; MAX_MAPPINGS],
                            dma_ref_count: 0,
                            pmm_order: None,
                        },
                    );
                }
            }
            _ => {}
        }
    }

    #[cfg(test)]
    pub(crate) fn test_insert_cap(
        &mut self,
        cnode_id: u64,
        slot: usize,
        mut cap: Capability,
    ) -> Result<(), &'static str> {
        self.test_materialize_object(&cap);
        if let Some(slot_gen) = self.test_slot_generation(cap.cap_type, cap.object_ref) {
            cap.object_gen = slot_gen;
        }
        // Test inserts charge the destination CNode's own principal —
        // fixtures install into their root, so this mirrors production's
        // holder-pays attribution.
        self.insert_cap_slot(cnode_id, slot, cap, cnode_id)
    }

    #[cfg(test)]
    fn test_slot_generation(&self, cap_type: CapType, id: u64) -> Option<u32> {
        let table = cap_type.registry_table()?;
        match table {
            TableId::CNode => Self::slot(&self.cnodes, id).map(|s| s.generation),
            TableId::Untyped => Self::slot(&self.untypeds, id).map(|s| s.generation),
            TableId::Endpoint => Self::slot(&self.endpoints, id).map(|s| s.generation),
            TableId::Notification => Self::slot(&self.notifications, id).map(|s| s.generation),
            TableId::Tcb => Self::slot(&self.tcbs, id).map(|s| s.generation),
            TableId::Frame => Self::slot(&self.frames, id).map(|s| s.generation),
            TableId::Vm => Self::slot(&self.vms, id).map(|s| s.generation),
            TableId::Vcpu => Self::slot(&self.vcpus, id).map(|s| s.generation),
            TableId::Gmem => Self::slot(&self.gmems, id).map(|s| s.generation),
            TableId::DmaDomain => Self::slot(&self.dma_domains, id).map(|s| s.generation),
        }
    }

    #[cfg(test)]
    pub(crate) fn test_slot_cap(&self, cnode_id: u64, slot: usize) -> Option<Capability> {
        self.cnode(cnode_id)?.get(slot)
    }

    /// R-19-3 test helper: is this endpoint registry slot occupied?
    #[cfg(test)]
    pub(crate) fn test_endpoint_exists(&self, id: u64) -> bool {
        Self::get_object(&self.endpoints, id).is_some()
    }

    #[cfg(test)]
    pub(crate) fn test_remove_cap(&mut self, cnode_id: u64, slot: usize) -> Option<Capability> {
        self.cnode_mut(cnode_id)?.remove(slot)
    }

    /// Lane-14 test helper: a deliberately funnel-bypassing raw slot
    /// write — a `CNode::insert` with no tripwires and no edge stamping.
    /// Exists ONLY to fixture states that could never arise through
    /// `insert_cap_slot` (e.g. a rights-poisoned cap) so tests can prove
    /// downstream paths still refuse or contain them.
    #[cfg(test)]
    pub(crate) fn test_raw_insert_cap(
        &mut self,
        cnode_id: u64,
        slot: usize,
        cap: Capability,
    ) -> Result<(), &'static str> {
        let cnode = self.cnode_mut(cnode_id).ok_or("invalid CNode object")?;
        f10_note_inserted_edge(&cap);
        if cnode.insert(slot, cap).is_some() {
            return Err("slot was occupied");
        }
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn test_copy_cap(
        &mut self,
        root_cnode_id: u64,
        source_cptr: u64,
        dest_cnode_cptr: u64,
        dest_slot: usize,
    ) -> Result<(), &'static str> {
        self.copy_cap_to_cnode_slot(root_cnode_id, source_cptr, dest_cnode_cptr, dest_slot)
    }

    #[cfg(test)]
    pub(crate) fn test_mint_cap(
        &mut self,
        root_cnode_id: u64,
        source_cptr: u64,
        dest_cnode_cptr: u64,
        dest_slot: usize,
        rights: CapRights,
        badge: u64,
    ) -> Result<(), &'static str> {
        self.mint_cap_to_cnode_slot(
            root_cnode_id,
            source_cptr,
            dest_cnode_cptr,
            dest_slot,
            rights,
            badge,
        )
    }

    #[cfg(test)]
    pub(crate) fn test_move_cap(
        &mut self,
        root_cnode_id: u64,
        source_cptr: u64,
        dest_cnode_cptr: u64,
        dest_slot: usize,
    ) -> Result<(), &'static str> {
        self.move_cap_between_slots(root_cnode_id, source_cptr, dest_cnode_cptr, dest_slot)
    }

    #[cfg(test)]
    pub(crate) fn test_revoke_cap(
        &mut self,
        root_cnode_id: u64,
        target_cptr: u64,
    ) -> Result<(), &'static str> {
        self.revoke_cap_in_slot(root_cnode_id, target_cptr)
            .map(|_| ())
    }

    /// Vm-family registry occupancy `(vms, vcpus, gmems)` — the R0.5 host
    /// tests use it for the no-half-created-object assertion.
    #[cfg(test)]
    pub(crate) fn test_vm_family_counts(&self) -> (usize, usize, usize) {
        (
            self.vms.iter().filter_map(|s| s.object.as_ref()).count(),
            self.vcpus.iter().filter_map(|s| s.object.as_ref()).count(),
            self.gmems.iter().filter_map(|s| s.object.as_ref()).count(),
        )
    }

    /// Test helper to mint a 4 KiB `Frame` object and a cap for it in
    /// `cnode_id`/`slot`. The physical base is a fixed test address; the
    /// owner root is left as `OWNER_ROOT_NONE` (the unattributed class)
    /// because the mapping path does not consult it for guest-memory
    /// install.
    /// Test helper to mint a `Notification` object and a cap for it in
    /// `cnode_id`/`slot`.
    #[cfg(test)]
    pub(crate) fn test_create_notification(
        &mut self,
        cnode_id: u64,
        slot: usize,
    ) -> Result<u64, &'static str> {
        let handle = self.alloc_notification(crate::ipc::notification::Notification::new())?;
        self.insert_cap_slot(
            cnode_id,
            slot,
            Capability::for_object(CapType::Notification, CapRights::ALL, handle),
            cnode_id,
        )
        .map(|_| handle.id)
    }

    #[cfg(test)]
    pub(crate) fn test_create_frame(
        &mut self,
        cnode_id: u64,
        slot: usize,
    ) -> Result<u64, &'static str> {
        let frame = FrameObject {
            phys_base: PhysAddr::new(0x1_0000_0000u64 + (slot as u64 * 0x1000)),
            size_bits: crate::syscall::FRAME_OBJECT_SIZE_BITS_4K,
            owner_cspace_root: OWNER_ROOT_NONE,
            mappings: [None; MAX_MAPPINGS],
            dma_ref_count: 0,
            pmm_order: None,
        };
        let handle = self.alloc_frame(frame)?;
        self.insert_cap_slot(
            cnode_id,
            slot,
            Capability::for_object(CapType::Frame, CapRights::ALL, handle),
            cnode_id,
        )
        .map(|_| handle.id)
    }

    /// Lane 14 (sec-capiso) test helper: mint a `Frame` or `IoMem` object
    /// (the shared `frames` table backs both) with an explicit
    /// `owner_cspace_root` — the IPC deposit gate consults it, so the
    /// cross-CSpace asymmetry tests need a real owner, not the
    /// `OWNER_ROOT_NONE` that `test_create_frame`/`test_materialize_object`
    /// install. The bare id resolves to the live generation-exact stamp
    /// inside this hold (L13-6).
    #[cfg(test)]
    pub(crate) fn test_create_frame_typed(
        &mut self,
        cnode_id: u64,
        slot: usize,
        cap_type: CapType,
        owner_cspace_root: u64,
    ) -> Result<u64, &'static str> {
        if !matches!(cap_type, CapType::Frame | CapType::IoMem) {
            return Err("test_create_frame_typed: not a frames-table type");
        }
        let frame = FrameObject {
            phys_base: PhysAddr::new(0x2_0000_0000u64 + (slot as u64 * 0x1000)),
            size_bits: crate::syscall::FRAME_OBJECT_SIZE_BITS_4K,
            // L13-6: the u64 test id resolves generation-exact inside
            // this hold, matching the production stamp path.
            owner_cspace_root: self.cspace_root_stamp(owner_cspace_root),
            mappings: [None; MAX_MAPPINGS],
            dma_ref_count: 0,
            pmm_order: None,
        };
        let handle = self.alloc_frame(frame)?;
        self.insert_cap_slot(
            cnode_id,
            slot,
            Capability::for_object(cap_type, CapRights::ALL, handle),
            cnode_id,
        )
        .map(|_| handle.id)
    }

    /// R-19-1 test helper: allocate a `DmaDomain` object and install its cap
    /// in `cnode_id`/`slot`. Returns the registry index and generation.
    #[cfg(test)]
    pub(crate) fn test_create_dma_domain(
        &mut self,
        cnode_id: u64,
        slot: usize,
    ) -> Result<(u64, u32), &'static str> {
        let handle = self
            .alloc_dma_domain()
            .map_err(|_| "DmaDomain allocation failed")?;
        self.insert_cap_slot(
            cnode_id,
            slot,
            Capability::for_object(CapType::DmaDomain, CapRights::DMA_DOMAIN_FAMILY, handle),
            cnode_id,
        )
        .map(|_| (handle.id, handle.generation))
    }

    /// R-19-1 test helper: allocate a `DmaDomain` object without installing
    /// a cap. The caller can build the cap with `Capability::for_object` and
    /// `test_insert_cap`.
    #[cfg(test)]
    pub(crate) fn test_alloc_dma_domain(&mut self) -> Result<ObjectHandle, &'static str> {
        self.alloc_dma_domain()
            .map_err(|_| "DmaDomain allocation failed")
    }

    /// R-19-1 test helper: free a `DmaDomain` object while leaving any caps
    /// to it in place (the cap then becomes a stale reference for tests).
    #[cfg(test)]
    pub(crate) fn test_free_dma_domain(&mut self, id: u64) {
        if let Some(slot) = Self::slot_mut(&mut self.dma_domains, id) {
            slot.object = None;
        }
    }

    /// REV-06 test helper: the authoritative handle for the live instance
    /// at `id` — tests that exercise `object_referenced*`/`reclaim_pins`
    /// build their argument through the same generation the slot holds.
    #[cfg(test)]
    pub(crate) fn test_handle_for(&self, cap_type: CapType, id: u64) -> Option<ObjectHandle> {
        self.live_handle(cap_type, id)
    }

    /// R-19-1 test helper: read the current generation of a `DmaDomain` slot.
    #[cfg(test)]
    pub(crate) fn test_dma_domain_generation(&self, id: u64) -> u32 {
        Self::slot(&self.dma_domains, id)
            .map(|s| s.generation)
            .unwrap_or(0)
    }

    /// R-19-1 test helper: seed a `DmaDomain` slot's generation (e.g. to
    /// `u32::MAX - 1` so the next allocation reaches the retire boundary).
    #[cfg(test)]
    pub(crate) fn test_set_dma_domain_generation(&mut self, id: u64, generation: u32) {
        if let Some(slot) = Self::slot_mut(&mut self.dma_domains, id) {
            slot.generation = generation;
        }
    }

    /// R-19-1 test helper: free a `Notification` object while leaving caps
    /// to it in place.
    #[cfg(test)]
    pub(crate) fn test_free_notification(&mut self, id: u64) {
        if let Some(slot) = Self::slot_mut(&mut self.notifications, id) {
            slot.object = None;
        }
    }

    /// Lane-14 test helper: free an `Untyped` object while leaving caps
    /// to it in place — the cap becomes a stale (dead-object) reference,
    /// and a subsequent `alloc_untyped` can recycle the slot at a bumped
    /// generation (the G-3 stale-generation fixture).
    #[cfg(test)]
    pub(crate) fn test_free_untyped(&mut self, id: u64) {
        if let Some(slot) = Self::slot_mut(&mut self.untypeds, id) {
            slot.object = None;
        }
    }

    /// Lane-14 test helper: free a `CNode` object while leaving caps to
    /// it in place — a cap naming it then resolves as empty, so it can
    /// never serve as a delegation destination.
    #[cfg(test)]
    pub(crate) fn test_free_cnode(&mut self, id: u64) {
        if let Some(slot) = Self::slot_mut(&mut self.cnodes, id) {
            slot.object = None;
        }
    }

    /// R-19-1 test helper: `cap_names_live_object` predicate.
    #[cfg(test)]
    pub(crate) fn test_cap_names_live_object(&self, cap: &Capability) -> bool {
        self.cap_names_live_object(cap)
    }

    /// R-19-1 test helper: `cap_edge_valid` predicate.
    #[cfg(test)]
    pub(crate) fn test_cap_edge_valid(cap: &Capability) -> bool {
        Self::cap_edge_valid(cap)
    }

    /// R-19-1 test helper: derive a child CDT node under an exact parent
    /// edge, exposing the R-19-1 `(node, gen)` tuple. The Lane-09 charge
    /// goes to `owner` — tests pass `test_cdt_owner(root)` or a
    /// `cdt::principal_key` fixture.
    #[cfg(test)]
    pub(crate) fn test_derive_cdt_node(
        parent: u32,
        parent_gen: u32,
        owner: CdtPrincipal,
    ) -> Result<(u32, u32), &'static str> {
        Self::derive_cdt_node(parent, parent_gen, owner)
    }

    /// Lane-09 test helper: the generation-exact quota principal for a
    /// live CNode id, for quota assertions and `test_derive_cdt_node`.
    #[cfg(test)]
    pub(crate) fn test_cdt_owner(&self, root_cnode_id: u64) -> Option<CdtPrincipal> {
        self.cdt_principal(root_cnode_id).ok()
    }

    pub(crate) fn tcb(&self, id: u64) -> Option<&TcbObject> {
        Self::get_object(&self.tcbs, id)
    }

    /// L13-6: the caller's root arrives as its generation-exact handle —
    /// a stale cap naming a recycled slot refuses outright instead of
    /// walking the newer occupant's CNode for authority it never held.
    pub fn caller_has_tcb_write_cap_for_vspace(
        &self,
        caller_root: ObjectHandle,
        target_vspace: PhysAddr,
    ) -> bool {
        if !self.slot_matches_handle(CapType::CNode, caller_root) {
            return false;
        }
        let Some(root_cnode) = self.cnode(caller_root.id) else {
            return false;
        };
        for slot_idx in 0..root_cnode.num_slots() {
            if let Some(cap) = root_cnode.get(slot_idx) {
                if cap.cap_type == CapType::Tcb && cap.has_right(CapRights::WRITE) {
                    if let Some(tcb_obj) = self.tcb(cap.object_ref) {
                        if let Some((thread_idx, bound_gen)) = tcb_obj.bound_thread() {
                            // L13-5: generation-exact — a binding whose
                            // thread died (and whose slot may have been
                            // recycled) must not confer authority over
                            // the recycled occupant's VSpace.
                            let has_matching_vspace =
                                crate::sched::scheduler::with_tcb_mut(thread_idx, |tcb| {
                                    tcb.generation == bound_gen
                                        && tcb.vspace_root == target_vspace
                                })
                                .unwrap_or(false);
                            if has_matching_vspace {
                                return true;
                            }
                        }
                    }
                }
            }
        }
        false
    }

    fn remove_thread_from_ipc_queues(&mut self, thread_idx: usize) {
        for slot in self.endpoints.iter_mut() {
            if let Some(endpoint) = slot.object.as_mut() {
                endpoint.remove_thread(thread_idx);
            }
        }
        for slot in self.notifications.iter_mut() {
            if let Some(notification) = slot.object.as_mut() {
                notification.remove_thread(thread_idx);
            }
        }
    }

    /// LANE-11: release every dead TCB-object binding that names
    /// `thread_idx`.
    ///
    /// Called from `delete_thread` once the scheduler slot is freed:
    /// `alloc_slot` recycles thread indices, so a stale
    /// `bound_thread_idx` would silently alias the next thread created
    /// in the slot - every `SYS_TCB_*` verb resolves its target through
    /// the binding - and `SYS_TCB_CREATE` refuses a still-bound object,
    /// which would strand a supervisor's retained TCB cap forever.
    /// TCB objects are scheduler-managed and survive deletion; this
    /// sweep is their only release point. Bindings naming other
    /// indices are untouched. Returns the number of bindings released.
    ///
    /// L13-5 (merge): the release must be generation-exact. The freed
    /// slot can be recycled between `*thread = None` and this sweep — a
    /// concurrent `SYS_TCB_CREATE` on another core allocates idx and
    /// stamps a binding to the fresh generation — so a bare-idx match
    /// would tear down the NEXT occupant's live binding too.
    /// `bound_thread_live_idx` tombstones only a dead
    /// (idx, generation) pair: an empty slot or a generation mismatch
    /// releases; a binding stamped with the recycled slot's resident
    /// generation stays.
    pub(crate) fn unbind_tcbs_of_thread(&mut self, thread_idx: usize) -> usize {
        let mut released = 0usize;
        for slot in self.tcbs.iter_mut() {
            if let Some(tcb_obj) = slot.object.as_mut() {
                if tcb_obj.bound_thread_idx() == Some(thread_idx)
                    && tcb_obj.bound_thread_live_idx().is_none()
                {
                    tcb_obj.unbind_thread();
                    released += 1;
                }
            }
        }
        released
    }

    /// R-19-2 test helper: read the `ParentRef` of a registry slot.
    #[cfg(test)]
    pub(crate) fn test_slot_parent(&self, cap_type: CapType, id: u64) -> Option<ParentRef> {
        let table = cap_type.registry_table()?;
        Some(match table {
            TableId::CNode => Self::slot(&self.cnodes, id)?.parent,
            TableId::Untyped => Self::slot(&self.untypeds, id)?.parent,
            TableId::Endpoint => Self::slot(&self.endpoints, id)?.parent,
            TableId::Notification => Self::slot(&self.notifications, id)?.parent,
            TableId::Tcb => Self::slot(&self.tcbs, id)?.parent,
            TableId::Frame => Self::slot(&self.frames, id)?.parent,
            TableId::Vm => Self::slot(&self.vms, id)?.parent,
            TableId::Vcpu => Self::slot(&self.vcpus, id)?.parent,
            TableId::Gmem => Self::slot(&self.gmems, id)?.parent,
            TableId::DmaDomain => Self::slot(&self.dma_domains, id)?.parent,
        })
    }

    /// R-19-2 test helper: set the `ParentRef` of a registry slot.
    #[cfg(test)]
    pub(crate) fn test_set_slot_parent(&mut self, cap_type: CapType, id: u64, parent: ParentRef) {
        let Some(table) = cap_type.registry_table() else {
            return;
        };
        match table {
            TableId::CNode => Self::slot_mut(&mut self.cnodes, id).map(|s| s.parent = parent),
            TableId::Untyped => Self::slot_mut(&mut self.untypeds, id).map(|s| s.parent = parent),
            TableId::Endpoint => Self::slot_mut(&mut self.endpoints, id).map(|s| s.parent = parent),
            TableId::Notification => {
                Self::slot_mut(&mut self.notifications, id).map(|s| s.parent = parent)
            }
            TableId::Tcb => Self::slot_mut(&mut self.tcbs, id).map(|s| s.parent = parent),
            TableId::Frame => Self::slot_mut(&mut self.frames, id).map(|s| s.parent = parent),
            TableId::Vm => Self::slot_mut(&mut self.vms, id).map(|s| s.parent = parent),
            TableId::Vcpu => Self::slot_mut(&mut self.vcpus, id).map(|s| s.parent = parent),
            TableId::Gmem => Self::slot_mut(&mut self.gmems, id).map(|s| s.parent = parent),
            TableId::DmaDomain => {
                Self::slot_mut(&mut self.dma_domains, id).map(|s| s.parent = parent)
            }
        };
    }

    /// R-19-2 test helper: true if `untyped_id` has at least one live child
    /// in any registry table.
    #[cfg(test)]
    pub(crate) fn test_untyped_has_live_child(&self, untyped_id: u64) -> bool {
        if let Some(slot) = Self::slot(&self.untypeds, untyped_id) {
            let parent_ref = ParentRef::Untyped {
                index: untyped_id as u16,
                generation: slot.generation,
            };
            self.has_live_child_with_parent(parent_ref)
        } else {
            false
        }
    }
}

pub fn create_root_cspace(profile: RootCspaceProfile) -> Result<Capability, &'static str> {
    CAP_SPACE.lock().create_root_cspace(profile)
}

/// System-manager bootstrap root (ADR-0005): the kernel loader's
/// directly-loaded system process only.
pub fn create_process_root_cspace() -> Result<Capability, &'static str> {
    CAP_SPACE
        .lock()
        .create_root_cspace(RootCspaceProfile::SystemManager)
}

/// Minimal bootstrap root (ADR-0005): self CNode + one bootstrap Untyped.
pub fn create_minimal_root_cspace() -> Result<Capability, &'static str> {
    CAP_SPACE
        .lock()
        .create_root_cspace(RootCspaceProfile::Minimal)
}

/// REV-01: the walk root arrives as the retained `Capability` — the root
/// handle is revalidated (exact generation + live edge) inside the
/// use-side hold, so a recycled root is never walked.
pub fn lookup_cap(root: &Capability, cptr: u64) -> Option<Capability> {
    let space = CAP_SPACE.lock();
    // F-L14-1: a live non-CNode root resolves nothing, same as a dead
    // one (`require_live_cnode_root`).
    space.require_live_cnode_root(root).ok()?;
    space.lookup_slot_cap(root.object_ref, cptr)
}

/// REV-01: `cap_usable` under the `CAP_SPACE` hold — the point-of-use
/// check for caps retained outside a CNode (TCB cspace_root,
/// fault_handler, IRQ bindings).
pub fn cap_still_live(cap: &Capability) -> bool {
    CAP_SPACE.lock().cap_usable(cap)
}

/// REV-01: resolvers take the full `Capability` — `cap_usable` requires
/// the exact `(type, id, generation)` match plus a live edge inside the
/// use-side hold. Stale/revoked caps resolve nothing.
pub fn cnode_radix_bits(cap: &Capability) -> Option<u8> {
    let space = CAP_SPACE.lock();
    // F-L14-1: the queried root must be a live CNode cap — not a live
    // cap of another type whose object_ref collides with a CNode id.
    space.require_live_cnode_root(cap).ok()?;
    space.cnode(cap.object_ref).map(|c| c.radix_bits())
}

pub fn with_endpoint_mut<F, R>(cap: &Capability, f: F) -> Option<R>
where
    F: FnOnce(&mut IpcEndpoint) -> R,
{
    let mut space = CAP_SPACE.lock();
    if !space.cap_usable(cap) {
        return None;
    }
    let endpoint = space.endpoint_mut(cap.object_ref)?;
    Some(f(endpoint))
}

pub fn with_notification_mut<F, R>(cap: &Capability, f: F) -> Option<R>
where
    F: FnOnce(&mut Notification) -> R,
{
    let mut space = CAP_SPACE.lock();
    if !space.cap_usable(cap) {
        return None;
    }
    let notification = space.notification_mut(cap.object_ref)?;
    Some(f(notification))
}

pub(crate) fn remove_thread_from_ipc_queues(thread_idx: usize) {
    CAP_SPACE.lock().remove_thread_from_ipc_queues(thread_idx);
}

/// LANE-03: `delete_thread` callsite context runs with no CAP_SPACE
/// hold (same lock-order contract as `remove_thread_from_ipc_queues`
/// — CAP_SPACE is taken here, never under a scheduler lock).
pub(crate) fn unbind_tcb_objects_for_thread(thread_idx: usize) -> usize {
    CAP_SPACE.lock().unbind_tcbs_of_thread(thread_idx)
}

/// L07 dead-endpoint delivery: `thread_idx` died. For every endpoint it
/// was the recorded server of — one with no other live receiver parked —
/// fail each queued sender with `error` (a bounded typed failure, never
/// a wedge) and latch the endpoint server-dead so later sends fail
/// immediately until a receiver re-engages. The error stamps run under
/// the CAP_SPACE hold; the wakes run after it is released — the same
/// collect-then-unblock discipline as the IPC-timeout purge, so this
/// never takes a ready-queue lock while holding CAP_SPACE.
pub(crate) fn fail_dead_server_endpoints(thread_idx: usize, error: u64) {
    let mut woken: heapless::Vec<
        crate::ipc::endpoint::PoppedPeer,
        { crate::sched::scheduler::MAX_THREADS },
    > = heapless::Vec::new();
    {
        let mut space = CAP_SPACE.lock();
        for slot in space.endpoints.iter_mut() {
            if let Some(endpoint) = slot.object.as_mut() {
                endpoint.dead_server_drain(thread_idx, error, &mut woken);
            }
        }
    }
    for peer in woken {
        crate::sched::scheduler::unblock_thread_at_gen(peer.idx, Some(peer.generation));
    }
}

pub(crate) fn remove_timed_out_thread_from_ipc_queues(thread_idx: usize, generation: u64) -> bool {
    let mut space = CAP_SPACE.lock();
    let live = crate::sched::scheduler::with_tcb_mut(thread_idx, |tcb| {
        tcb.generation == generation && !tcb.dying && tcb.ipc_timed_out
    }).unwrap_or(false);
    if live {
        space.remove_thread_from_ipc_queues(thread_idx);
    }
    live
}

/// REV-01: every operation that walks a CSpace root takes the retained
/// root `Capability` — `cap_usable` revalidates the exact live instance
/// (generation + edge) inside the operation's own `CAP_SPACE` hold, so a
/// recycled root can never be walked.
pub fn retype_into_slot(
    root: &Capability,
    source: &Capability,
    dest_cptr: u64,
    object_type: CapType,
    object_size_bits: u8,
    count: usize,
) -> Result<Capability, &'static str> {
    let mut space = CAP_SPACE.lock();
    // F-L14-1: a live non-CNode root is refused before its object_ref
    // is walked as a CNode id (`require_live_cnode_root`).
    space.require_live_cnode_root(root)?;
    // G-3 (lane-14 sec-capiso): `source` is revalidated inside THIS hold
    // by `cap_usable` — the caller's lookup ran under a previous hold, so
    // generation-exact + edge-valid identity is what confines the carve
    // to the untyped the caller actually resolved.
    space.retype_cap_into_slot(
        root.object_ref,
        source,
        dest_cptr,
        object_type,
        object_size_bits,
        count,
    )
}

pub fn copy_cap_to_cnode_slot(
    root: &Capability,
    source_cptr: u64,
    dest_cnode_cptr: u64,
    dest_slot: usize,
) -> Result<(), &'static str> {
    let mut space = CAP_SPACE.lock();
    // F-L14-1: a live non-CNode root is refused before its object_ref
    // is walked as a CNode id (`require_live_cnode_root`).
    space.require_live_cnode_root(root)?;
    space.copy_cap_to_cnode_slot(root.object_ref, source_cptr, dest_cnode_cptr, dest_slot)
}

pub fn mint_cap_to_cnode_slot(
    root: &Capability,
    source_cptr: u64,
    dest_cnode_cptr: u64,
    dest_slot: usize,
    new_rights: CapRights,
    badge: u64,
) -> Result<(), &'static str> {
    let mut space = CAP_SPACE.lock();
    // F-L14-1: a live non-CNode root is refused before its object_ref
    // is walked as a CNode id (`require_live_cnode_root`).
    space.require_live_cnode_root(root)?;
    space.mint_cap_to_cnode_slot(
        root.object_ref,
        source_cptr,
        dest_cnode_cptr,
        dest_slot,
        new_rights,
        badge,
    )
}

pub fn move_cap_between_slots(
    root: &Capability,
    source_cptr: u64,
    dest_cnode_cptr: u64,
    dest_slot: usize,
) -> Result<(), &'static str> {
    let mut space = CAP_SPACE.lock();
    // F-L14-1: a live non-CNode root is refused before its object_ref
    // is walked as a CNode id (`require_live_cnode_root`).
    space.require_live_cnode_root(root)?;
    space.move_cap_between_slots(root.object_ref, source_cptr, dest_cnode_cptr, dest_slot)
}

/// NEW-2: does the capability system own `phys`? Locks CAP_SPACE — the
/// caller must NOT hold PMM (CAP_SPACE → PMM is the only legal order).
pub(crate) fn cap_owns_phys(phys: crate::mm::address::PhysAddr) -> bool {
    CAP_SPACE.lock().cap_owns_phys(phys)
}

/// C2-N1: drop every frame-mapping record naming the dead VSpace `root`.
/// Called by `destroy_vspace` after the registry record clears; the
/// retain path in `unmap_frame_translations` converges through this
/// sweep. Locks CAP_SPACE — same order rule as `cap_owns_phys`.
pub(crate) fn drop_dead_vspace_records(root: crate::mm::address::PhysAddr) {
    CAP_SPACE.lock().drop_dead_vspace_records(root);
}

pub fn revoke_cap_in_slot(
    root: &Capability,
    target_cptr: u64,
) -> Result<(bool, usize), &'static str> {
    // F-10 audit: caller identity read before CAP_SPACE (scheduler locks
    // never nest inside the capability lock).
    let caller = crate::sched::scheduler::current_thread_idx();
    let mut audit = None;
    let result = {
        let mut space = CAP_SPACE.lock();
        // F-L14-1: a live non-CNode root is refused before its object_ref
        // is walked as a CNode id (`require_live_cnode_root`).
        space.require_live_cnode_root(root).and_then(|()| {
            space.revoke_cap_in_slot_audited(root.object_ref, target_cptr, &mut audit)
        })
    };
    // L07 revoke-drain: any endpoint/notification whose last cap this
    // revoke swept was freed under the hold with its waiters stamped —
    // wake them now that CAP_SPACE is dropped. Drained unconditionally,
    // error path included: a partially-completed teardown still owes
    // its stamped waiters a wake.
    drain_ipc_wakes();
    if let Some(rec) = audit {
        f10_emit(&rec, caller);
    }
    f10_summary_tick();
    result
}

/// LANE-09: `SYS_UNTYPED_RESET` entry — zero the named untyped's
/// watermark iff no live registry object still names it as parent.
/// `Ok(true)` reset, `Ok(false)` busy (`SYS_ERR_UNTYPED_BUSY`), `Err`
/// cap/liveness failure (`u64::MAX` at the syscall arm).
pub fn untyped_pool_reset(root: &Capability, cptr: u64) -> Result<bool, &'static str> {
    let mut space = CAP_SPACE.lock();
    // F-L14-1: a live non-CNode root is refused before its object_ref
    // is walked as a CNode id (`require_live_cnode_root`).
    space
        .require_live_cnode_root(root)
        .and_then(|()| space.untyped_pool_reset(root.object_ref, cptr))
}

pub fn with_frame_mut<F, R>(cap: &Capability, f: F) -> Option<R>
where
    F: FnOnce(&mut FrameObject) -> R,
{
    let mut space = CAP_SPACE.lock();
    if !space.cap_usable(cap) {
        return None;
    }
    let frame = space.frame_mut(cap.object_ref)?;
    Some(f(frame))
}

pub(crate) fn with_tcb_object_mut<F, R>(cap: &Capability, f: F) -> Option<R>
where
    F: FnOnce(&mut TcbObject) -> R,
{
    let mut space = CAP_SPACE.lock();
    if !space.cap_usable(cap) {
        return None;
    }
    let tcb = space.tcb_mut(cap.object_ref)?;
    Some(f(tcb))
}

#[allow(dead_code)]
pub fn bootstrap_untyped_slot() -> u64 {
    ROOT_UNTYPED_SLOT as u64
}

pub fn is_address_in_usable_ram(phys_addr: u64, size: u64) -> bool {
    let boot_info = unsafe { crate::BOOT_INFO };
    // A wrapped `phys_addr + size` must not alias back into a region: compute
    // both ends with checked arithmetic and treat overflow as "not usable".
    let Some(phys_end) = phys_addr.checked_add(size) else {
        return false;
    };
    if let Some(info) = boot_info {
        let regions = info.memory_map.regions();
        for region in regions {
            if region.kind == veridian_shared::boot_info::MemoryRegionKind::Usable {
                let Some(region_end) = region.start.checked_add(region.size) else {
                    continue;
                };
                if phys_addr >= region.start && phys_end <= region_end {
                    return true;
                }
            }
        }
    }
    false
}

// ─── CSpace teardown (A2, PLAN-PHASE7 7.2) ──────────────────────────────

/// Typed-registry occupancy snapshot for conservation assertions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegistryCounts {
    pub cnodes: usize,
    pub untypeds: usize,
    pub endpoints: usize,
    pub notifications: usize,
    pub tcbs: usize,
    pub frames: usize,
    /// R0.5 Vm-family registries (Phase 14 / A1).
    pub vms: usize,
    pub vcpus: usize,
    pub gmems: usize,
}

/// Current typed-registry occupancy (A2 conservation baseline).
pub fn registry_counts() -> RegistryCounts {
    let space = CAP_SPACE.lock();
    RegistryCounts {
        cnodes: space
            .cnodes
            .iter()
            .filter_map(|s| s.object.as_ref())
            .count(),
        untypeds: space
            .untypeds
            .iter()
            .filter_map(|s| s.object.as_ref())
            .count(),
        endpoints: space
            .endpoints
            .iter()
            .filter_map(|s| s.object.as_ref())
            .count(),
        notifications: space
            .notifications
            .iter()
            .filter_map(|s| s.object.as_ref())
            .count(),
        tcbs: space.tcbs.iter().filter_map(|s| s.object.as_ref()).count(),
        frames: space
            .frames
            .iter()
            .filter_map(|s| s.object.as_ref())
            .count(),
        vms: space.vms.iter().filter_map(|s| s.object.as_ref()).count(),
        vcpus: space.vcpus.iter().filter_map(|s| s.object.as_ref()).count(),
        gmems: space.gmems.iter().filter_map(|s| s.object.as_ref()).count(),
    }
}

/// Reclaim report for A2 conservation assertions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DestroyCspaceReport {
    pub cnodes: usize,
    pub untypeds: usize,
    pub endpoints: usize,
    pub notifications: usize,
    pub tcbs: usize,
    pub frames: usize,
    /// R0.5 Vm-family object frees (Phase 14 — populated by the §9
    /// teardown pass landing in 14.4; zero until then).
    pub vcpus_freed: usize,
    pub vms_freed: usize,
    pub gmems_freed: usize,
    /// R0.6 DmaDomain object frees (Phase 18 / A3).
    pub dma_domains_freed: usize,
    /// §9.6 backend-op failures quarantined and logged (the pass continues;
    /// the object is leaked visibly rather than panicking).
    pub quarantined: usize,
    /// R-19-2: untypeds whose slot was cleared but whose range did not
    /// return to the PMM (Foreign provenance, or pinned by live children
    /// once R-19-2 parentage lands). Counted as a bounded, visible leak.
    pub untypeds_pinned: usize,
    /// Physical bytes returned to the PMM (untyped ranges + directly-owned
    /// frames not covered by a freed untyped).
    pub phys_bytes_freed: u64,
    /// R-19-1: at least one `IoPort` cap was swept out of a CNode during
    /// the foreign-CSpace cleanup. The dispatcher uses this to trigger the
    /// `recompute_ioport_ranges` sweep for affected threads.
    pub removed_ioport: bool,
    /// R-19-2/A-19-2: event log of object frees in teardown-rank order.
    /// Each entry is (cap_type, object_id, rank). Used to assert ordering
    /// instead of end-state counts.
    pub events: heapless::Vec<(CapType, u64, u8), 256>,
    /// R-19-2: IoMem slots reclaimed from the shared `frames` table.
    pub iomems: usize,
    /// R-19-3 §3.4: candidates that were NOT teardown-eligible and are
    /// retained (zero on the fail-closed destroy path, which refuses
    /// before mutating instead of retaining).
    pub retained: usize,
    /// R-19-3 §3.7: orphan registry objects collected by the bounded
    /// sweep that runs at the tail of a successful destroy.
    pub orphans_freed: usize,
}

impl DestroyCspaceReport {
    fn empty() -> Self {
        Self {
            cnodes: 0,
            untypeds: 0,
            endpoints: 0,
            notifications: 0,
            tcbs: 0,
            frames: 0,
            vcpus_freed: 0,
            vms_freed: 0,
            gmems_freed: 0,
            dma_domains_freed: 0,
            quarantined: 0,
            untypeds_pinned: 0,
            phys_bytes_freed: 0,
            removed_ioport: false,
            events: heapless::Vec::new(),
            iomems: 0,
            retained: 0,
            orphans_freed: 0,
        }
    }
}

/// R-19-3 §3.3: input to the shared reclaim pass.
struct ReclaimScope<'a> {
    /// Objects that just lost authority — every cap in the destroyed tree
    /// for `destroy_cspace`; every cap the revoke sweep removed for
    /// `revoke_cap_in_slot`.
    candidates: &'a heapless::Vec<(CapType, ObjectHandle), 256>,
    /// CNode ids being destroyed; empty for the revoke trigger.
    tree: &'a heapless::Vec<u64, 64>,
    /// LANE-03 self-exit teardown: when true, a root CNode still
    /// referenced by a FOREIGN cap after Phase 2b teardown is RETAINED
    /// (counted, orphan-sweep eligible) instead of refusing the destroy.
    /// Only `destroy_cspace_self_exit` sets this — the exiting process
    /// cannot drop a supervisor's mint-root cap it does not own, and a
    /// refusal would leave an immortal zombie whose spawn row can never
    /// be reaped (REV-05 precedent: a foreign-ownership pin is retain
    /// semantics, never a refusal).
    retain_referenced_root: bool,
}

/// R-19-3 §3.7: why an unreferenced object is still not reclaimable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PinReason {
    /// Frame/IoMem still DMA-mapped into a domain (`dma_ref_count > 0`).
    DmaRefCount,
    /// An untyped still has a live carved child (`ParentRef` scan).
    UntypedChildren,
    /// A-16-5: the `DmaDomain` is not `Quiesced`/confirmed-`Quarantined`.
    DomainNotEligible,
    /// vCPU `Entered`, or a runner in the prepare→run window.
    VcpuInFlight,
    /// A live `Vm` object still names this `GuestMemory` (`vm.gmem_id`).
    GmemOwnedByLiveVm,
    /// The CNode is a live thread's `cspace_root` (§3.11.2).
    CspaceRoot,
    /// TCB lifecycle is scheduler-owned — never cap-reclaimed.
    SchedulerManaged,
}

/// R-19-3 §3.7: counters from one bounded orphan-sweep invocation.
#[derive(Debug, Default)]
pub(crate) struct OrphanReport {
    /// Occupied registry slots inspected.
    pub scanned: usize,
    /// Objects actually freed.
    pub freed: usize,
    /// Unreferenced objects kept alive by a `reclaim_pins` hit.
    pub pinned: usize,
    /// Registry slots walked this call (occupied or not) — the budget
    /// consumption the drain's revolution bound accounts.
    pub visited: usize,
    /// Items that remain live deferred work: non-domain pin retentions,
    /// refused enqueues, failed frees — exactly the set that re-marked
    /// `ORPHAN_STATE` during this call.
    pub retained: usize,
}

/// Destroy a CSpace by root CNode id: walk the whole CNode tree (the root
/// plus any CNode caps it contains), revoke every capability's CDT node,
/// clear the slots, free every typed object that has no remaining
/// reference in ANY cnode, and return physical memory to the PMM:
/// each freed untyped's whole range (retyped children live inside it and
/// are NEVER freed separately — no double reclaim), plus frames not
/// covered by a freed untyped range.
///
impl CapabilitySpace {
    /// CAP_SPACE is held across the walk and the frees (bounded: candidates
    /// ≤ tree slots; the no-reference scan is registry-wide but read-only).
    /// Fail-closed: unknown root, or a TCB object still installed in the
    /// scheduler, refuses the destroy (A3 owns thread teardown ordering).
    ///
    /// R-19-3 §3.3: this trigger only builds the `ReclaimScope`; the reclaim
    /// work itself lives in `reclaim_pass`, shared with the revoke trigger.
    pub(crate) fn destroy_cspace(
        &mut self,
        root_cnode_id: u64,
    ) -> Result<DestroyCspaceReport, &'static str> {
        self.destroy_cspace_inner(root_cnode_id, false)
    }

    /// LANE-03 self-exit variant: identical teardown, but a root CNode
    /// still referenced by a FOREIGN cap after teardown is retained
    /// rather than refused. `SYS_PROCESS_EXIT` runs this: the spawn
    /// service's mint-root cap (init slot 250+row*10) necessarily pins
    /// the child's root CNode — the dying process cannot release a cap
    /// it does not own — and the supervisor's later `cnode_revoke`
    /// drops the last reference, freeing the object. Every other
    /// fail-closed preflight (TCB-owned, DMA quiescence, vCPU park)
    /// still refuses.
    pub(crate) fn destroy_cspace_self_exit(
        &mut self,
        root_cnode_id: u64,
    ) -> Result<DestroyCspaceReport, &'static str> {
        self.destroy_cspace_inner(root_cnode_id, true)
    }

    fn destroy_cspace_inner(
        &mut self,
        root_cnode_id: u64,
        retain_referenced_root: bool,
    ) -> Result<DestroyCspaceReport, &'static str> {
        let space = self;
        if space.cnode(root_cnode_id).is_none() {
            return Err("unknown root CNode");
        }

        // Phase 1: collect the CNode tree (root + CNode caps found inside),
        // bounded by the registry size.
        let mut tree: heapless::Vec<u64, 64> = heapless::Vec::new();
        tree.push(root_cnode_id)
            .map_err(|_| "cspace tree too deep")?;
        let mut scan = 0usize;
        while scan < tree.len() {
            let id = tree[scan];
            scan += 1;
            let Some(cnode) = space.cnode(id) else {
                continue;
            };
            let slots = cnode.num_slots();
            for i in 0..slots {
                if let Some(cap) = cnode.get(i) {
                    if cap.cap_type == CapType::CNode
                        && cap.object_ref != 0
                        && cap.object_ref != id
                        && !tree.contains(&cap.object_ref)
                    {
                        tree.push(cap.object_ref)
                            .map_err(|_| "cspace tree too deep")?;
                    }
                }
            }
        }

        // Phase 2: collect object candidates by reading the CSpace tree.
        // Slots are not cleared yet; all fail-closed preflight gates must run
        // before any mutation or free (A3 TCB ordering, §9.4 vCPU park gate).
        // R-19-3: candidates carry the full `ObjectHandle` — generation is
        // re-checked per cap inside the reference predicates.
        // REV-06: dedup is the full identity triple — two generations of
        // one slot are distinct candidates, never merged.
        let mut candidates: heapless::Vec<(CapType, ObjectHandle), 256> = heapless::Vec::new();
        for &id in tree.iter() {
            let Some(cnode) = space.cnode(id) else {
                continue;
            };
            let slots = cnode.num_slots();
            for i in 0..slots {
                if let Some(cap) = cnode.get(i) {
                    if cap.object_ref != 0
                        && !candidates.iter().any(|(t, h)| {
                            *t == cap.cap_type && *h == ObjectHandle {
                                id: cap.object_ref,
                                generation: cap.object_gen,
                            }
                        })
                    {
                        candidates
                            .push((
                                cap.cap_type,
                                ObjectHandle {
                                    id: cap.object_ref,
                                    generation: cap.object_gen,
                                },
                            ))
                            .map_err(|_| "cspace object overflow")?;
                    }
                }
            }
        }

        let mut report = space.reclaim_pass(ReclaimScope {
            candidates: &candidates,
            tree: &tree,
            retain_referenced_root,
        })?;

        // R-19-3 §3.7: bounded orphan sweep at the tail of a successful
        // destroy — the backstop that makes every other path
        // best-effort-safe. Cursor-based, O(budget); the dedicated drain
        // point lands in 19.9.
        let orphans = space.orphan_sweep(ORPHAN_SWEEP_BUDGET);
        report.orphans_freed = orphans.freed;

        Ok(report)
    }

    /// R-19-3 §3.3: one reclaim pass, two triggers. The phases keep their
    /// pre-19.8 order and meaning — zero-mutation preflights → park gate →
    /// (destroy only) revoke+sweep → ranked free → (destroy only) root free.
    ///
    /// Trigger semantics differ in failure handling only (§3.4):
    ///
    /// - `tree` non-empty (destroy): preflights are fail-closed with zero
    ///   mutation — a live caller exists to be told "quiesce/park first".
    /// - `tree` empty (revoke): Phase A authority removal already happened
    ///   unconditionally; nothing in Phase B may fail. An object that is
    ///   not teardown-eligible is *retained* (counted), never an error.
    fn reclaim_pass(&mut self, scope: ReclaimScope<'_>) -> Result<DestroyCspaceReport, &'static str> {
        let space = self;
        let destroying = !scope.tree.is_empty();
        let mut report = DestroyCspaceReport::empty();

        // 19.13 test seam (REV-09): inject an internal Phase-B error to
        // prove the revoke-mode interface never maps `Err` to clean
        // success — the caller folds it into retained + orphan work.
        #[cfg(test)]
        if !destroying && TEST_RECLAIM_PASS_ERR.swap(false, Ordering::AcqRel) {
            return Err("injected Phase-B error");
        }

        // Phase 1: zero-mutation preflights — destroy trigger only.
        if destroying {
            // A3 hardening: a TCB object still installed in this CSpace
            // refuses the destroy BEFORE any mutation.
            if scope
                .candidates
                .iter()
                .any(|(cap_type, _)| *cap_type == CapType::Tcb)
            {
                return Err("cspace still owns a TCB object (A3 ordering)");
            }

            // Phase 2.4: R0.6 DmaDomain quiescence preflight.  A DmaDomain
            // that will be freed by this destroy must already be
            // `Quiesced`, or `Quarantined` with `containment_confirmed`
            // (A-16-5).  If it is still referenced by a valid cap outside
            // the destroyed tree, it survives and need not be checked.
            space.dma_domain_teardown_preflight(scope.candidates, scope.tree)?;
        }

        // Phase 2.5: §9.4 vCPU park gate.  Set the dying latch on every
        // candidate vCPU; refuse if any is `Entered` or has a runner in the
        // prepare→run window.  This is the LAST fail-closed gate; after
        // this point we are committed.  For the revoke trigger a refusal
        // defers the WHOLE reclaim (§3.11.3) — every candidate is retained
        // and the orphan sweep retries it later.
        let latched = match space.park_preflight(scope.candidates) {
            Ok(latched) => latched,
            Err(err) => {
                if destroying {
                    return Err(err);
                }
                report.retained += scope.candidates.len();
                // REV-03: the whole deferred pass is generic orphan work —
                // the next drain point must retry it.
                mark_orphan_work();
                return Ok(report);
            }
        };

        // Worklist: (cap_type, handle).  Ruling 8 (amended): EVERY
        // candidate passes `reclaim_pins` at free time on EVERY trigger —
        // pins retain, never refuse. The revoke trigger's list, the
        // destroy-tree candidates, and foreign corpses swept on the
        // destroy path share the same identity → reference → pin → free
        // ordering.
        let mut worklist: heapless::Vec<(CapType, ObjectHandle), 512> =
            heapless::Vec::new();
        for &(cap_type, handle) in scope.candidates.iter() {
            // REV-09: an omitted worklist entry is retained Phase-B work.
            if worklist.push((cap_type, handle)).is_err() {
                report.retained += 1;
                mark_orphan_work();
            }
        }

        // Phase 2b (destroy trigger): now that all gates passed, revoke the
        // tree's CDT edges and sweep every CNode for dead caps. The
        // revoke+sweep runs under one CDT guard so a stale edge cannot be
        // resurrected between the two steps.  R-19-1 §1.6 / R-19-3 §3.3:
        // the sweep feeds the reclaim worklist; it is bounded at 512 total
        // entries and on overflow truncates rather than failing the
        // destroy (a bookkeeping vector must never veto authority removal).
        if destroying {
            let mut cdt = CDT.lock();
            for &id in scope.tree.iter() {
                let Some(cnode) = space.cnode_mut(id) else {
                    continue;
                };
                let slots = cnode.num_slots();
                for i in 0..slots {
                    if let Some(cap) = cnode.remove(i) {
                        if Self::cap_edge_valid_with(&cap, &cdt) {
                            cdt.revoke(cap.cdt_node);
                        }
                    }
                }
            }
            // Total sweep: a dead cap left in a foreign CSpace is now inert
            // (it can never resolve), but it still occupies a slot. Removing it
            // keeps destination_slot_is_empty honest and prevents a slow slot
            // leak; it also feeds the reclaim worklist.
            for cnode_slot in space.cnodes.iter_mut() {
                let Some(cnode) = cnode_slot.object.as_mut() else {
                    continue;
                };
                let slots = cnode.num_slots();
                for i in 0..slots {
                    if let Some(cap) = cnode.remove(i) {
                        if !Self::cap_edge_valid_with(&cap, &cdt) {
                            if cap.cap_type == CapType::IoPort {
                                report.removed_ioport = true;
                            }
                            // REV-03/REV-09: a truncated sweep entry is
                            // retained Phase-B work, flagged for the
                            // generic orphan progress point.
                            if worklist
                                .push((
                                    cap.cap_type,
                                    ObjectHandle {
                                        id: cap.object_ref,
                                        generation: cap.object_gen,
                                    },
                                ))
                                .is_err()
                            {
                                report.retained += 1;
                                mark_orphan_work();
                            }
                        } else {
                            // Valid caps in foreign CSpaces are left in place;
                            // only corpses are swept.
                            //
                            // F-L14-3 funnel note: this raw `CNode::insert`
                            // is NOT an authority insertion — it restores
                            // the exact cap just removed from this same
                            // slot, unmodified, after `cap_edge_valid_with`
                            // proved the edge live. The funnel checks are
                            // inapplicable by construction: the slot is
                            // provably empty (this loop just removed its
                            // occupant), the cap passed the funnel when it
                            // was first installed, and a fallible call here
                            // could strand the sweep pass mid-iteration.
                            cnode.insert(i, cap);
                        }
                    }
                }
            }
            // F-10: this total sweep just removed every dead-edge cap from
            // every registry CNode (the edges the destroy revoked above
            // included) — the CNode slot index is exact again, so the
            // next SYS_CNODE_REVOKE may take the indexed sweep.
            super::cnode::cdt_slot_index_set_stale(false);
            drop(cdt);
        }

        // Phase 3: ranked free pass (A-19-2).
        // R0.6 §3.1: Vcpu(1) → Vm(2) → DmaDomain(3) → GuestMemory(4) → residual(5) → Untyped(6).
        // Untyped moves to the terminal rank so children are freed before the
        // parent range is returned to the PMM (§2.5). Residual rank 5 covers
        // CNode, Endpoint, Notification, Frame and IoMem.
        let destroy_root = scope.tree.first().copied();
        for rank in 1u8..=6u8 {
            for &(cap_type, handle) in worklist.iter() {
                let obj_id = handle.id;
                let cap_rank = CapabilitySpace::teardown_rank(cap_type);
                if cap_rank != Some(rank) && !(rank == 5 && cap_rank.is_none()) {
                    continue;
                }
                // §3.7 / REV-06 / REV-04 / ruling 8 ordering — uniform for
                // EVERY candidate on EVERY trigger (the `pin_check`
                // asymmetry is gone; REV-05):
                //   1. generation-authoritative identity — a stale handle is
                //      a no-op, never a touch of the recycled occupant;
                //   2. surviving valid cap — still authorized, never pinned,
                //      never enqueued (a non-last cap's object is untouched);
                //   3. pin enumeration — RETAIN semantics on all triggers
                //      (the object survives, the dead cap is gone either
                //      way; the destroy trigger's refuse-preflights above
                //      are unchanged). Co-candidate pins need no exclusion:
                //      the pin is re-checked at free time and the ranked
                //      order resolves it (Vm rank 2 before GuestMemory
                //      rank 4, children rank 5 before Untyped rank 6).
                if !space.slot_matches_handle(cap_type, handle) {
                    continue;
                }
                if space.object_referenced_valid(cap_type, handle) {
                    // NEW-1: a still-referenced candidate survives — the
                    // dying latches the park gate set must be released or
                    // every SYS_VCPU_RUN/PAUSE bricks with VcpuDying.
                    // Vcpu: its own latch. Vm: every vcpu in its table —
                    // one non-last Vm revoke must not brick the VM's
                    // whole vCPU set.
                    match cap_type {
                        CapType::Vcpu => {
                            if let Some(vcpu) = space.vcpu_object_mut(obj_id) {
                                vcpu.latch.lock().dying = false;
                            }
                        }
                        CapType::Vm => space.unlatch_vm_vcpus(obj_id),
                        _ => {}
                    }
                    continue;
                }
                if let Some(pin) = space.reclaim_pins(cap_type, handle) {
                    // A retained vCPU must not keep the dying latch the
                    // park gate set — it stays alive and runnable. A
                    // retained Vm's parked vCPUs are the same case.
                    match cap_type {
                        CapType::Vcpu => {
                            if let Some(vcpu) = space.vcpu_object_mut(obj_id) {
                                vcpu.latch.lock().dying = false;
                            }
                        }
                        CapType::Vm => space.unlatch_vm_vcpus(obj_id),
                        _ => {}
                    }
                    // §3.5: a domain that fails A-16-5 eligibility is
                    // queued for the deferred kernel quiesce — the drain
                    // runs the §3.2 sequence outside this pass.
                    // `VcpuInFlight` and other pins stay retained-only:
                    // they are retried by the orphan sweep, not the
                    // quiesce queue (different nature — the queue exists
                    // for the drain's quiesce work).
                    if pin == PinReason::DomainNotEligible {
                        let _ = enqueue_pending_reclaim(handle, pin);
                    }
                    if pin == PinReason::UntypedChildren {
                        report.untypeds_pinned += 1;
                    }
                    // REV-03: a non-domain retention is deferred orphan
                    // work — flag it for the next drain's sweep. The
                    // scheduler-managed TCB pin is permanent and owned by
                    // the scheduler, not pending cap-reclaim work.
                    if !matches!(
                        pin,
                        PinReason::DomainNotEligible | PinReason::SchedulerManaged
                    ) {
                        mark_orphan_work();
                    }
                    report.retained += 1;
                    continue;
                }

                match cap_type {
                    CapType::Vcpu => {
                        // REV-06: the owner match is generation-exact — a
                        // stale Vm candidate at the same slot must not absorb
                        // this vCPU's standalone free.
                        let owner_is_candidate = if let Some(vcpu) = space.vcpu_object(obj_id) {
                            worklist.iter().any(|&(t, h)| {
                                t == CapType::Vm
                                    && h.id == vcpu.vm_id
                                    && space.slot_matches_handle(t, h)
                            })
                        } else {
                            false
                        };
                        if owner_is_candidate {
                            continue;
                        }
                        // NEW-1: the generic referenced-skip above owns the
                        // referenced→unlatch path — no arm-level copy.
                        if !space.free_vcpu(handle, &mut report, 1) {
                            report.retained += 1;
                            mark_orphan_work();
                        }
                    }
                    CapType::Vm => {
                        // NEW-1: the generic referenced-skip above owns the
                        // referenced→unlatch-table path — no arm-level copy.
                        // REV-09: a refused helper is retained Phase-B
                        // work — counted and flagged, never silent.
                        if !space.free_vm(handle, &mut report) {
                            report.retained += 1;
                            mark_orphan_work();
                        }
                    }
                    CapType::DmaDomain => {
                        if space.object_referenced_valid(CapType::DmaDomain, handle) {
                            continue;
                        }
                        if !space.free_dma_domain(handle, &mut report) {
                            report.retained += 1;
                            mark_orphan_work();
                        }
                    }
                    CapType::GuestMemory => {
                        if space.object_referenced_valid(CapType::GuestMemory, handle) {
                            continue;
                        }
                        if !space.free_gmem(handle, &mut report) {
                            report.retained += 1;
                            mark_orphan_work();
                        }
                    }
                    CapType::CNode => {
                        if Some(obj_id) == destroy_root {
                            continue;
                        }
                        if space.object_referenced(cap_type, handle) {
                            continue;
                        }
                        if !space.free_residual_object(cap_type, handle, &mut report) {
                            report.retained += 1;
                            mark_orphan_work();
                        }
                    }
                    CapType::Untyped => {
                        if space.object_referenced_valid(CapType::Untyped, handle) {
                            continue;
                        }
                        if !space.free_untyped_object(handle, &mut report) {
                            report.retained += 1;
                            mark_orphan_work();
                        }
                    }
                    CapType::Endpoint | CapType::Notification => {
                        if space.object_referenced(cap_type, handle) {
                            continue;
                        }
                        if !space.free_residual_object(cap_type, handle, &mut report) {
                            report.retained += 1;
                            mark_orphan_work();
                        }
                    }
                    CapType::Tcb => {
                        continue;
                    }
                    CapType::Frame | CapType::IoMem => {
                        if space.object_referenced(cap_type, handle) {
                            continue;
                        }
                        if !space.free_frame_object(cap_type, handle, &mut report) {
                            report.retained += 1;
                            mark_orphan_work();
                        }
                    }
                    _ => {}
                }
            }
        }

        // Phase 4 (destroy trigger): free the root CNode (its self-cap was
        // cleared in phase 2b). REV-06: generation-exact — a stale root
        // handle never clears a recycled slot.
        if let Some(root_cnode_id) = destroy_root {
            let root_handle = space
                .live_handle(CapType::CNode, root_cnode_id)
                .unwrap_or(ObjectHandle {
                    id: root_cnode_id,
                    generation: GEN_NONE,
                });
            if !space.object_referenced(CapType::CNode, root_handle)
                && space.slot_matches_handle(CapType::CNode, root_handle)
            {
                space.cnodes[(root_cnode_id - 1) as usize].object = None;
                report.cnodes += 1;
            } else if !space.slot_matches_handle(CapType::CNode, root_handle) {
                // Stale root handle: the slot is already gone or recycled —
                // no-op, not an error.
            } else if scope.retain_referenced_root {
                // LANE-03 self-exit: the remaining reference is a
                // foreign mint-root cap the dying process cannot drop
                // (spawn service holds it for exactly this moment).
                // Phase 2b already revoked every cap INSIDE the tree —
                // authority is gone; the empty root object is a corpse
                // whose free rides on the supervisor's later revoke
                // (or the orphan sweep). Retained, never a refusal —
                // refusing strands an immortal zombie the row model
                // can never reap. Latches stay latched: the destroy
                // committed, same as the fully-freed path.
                report.retained += 1;
                mark_orphan_work();
            } else {
                // LANE-11: a still-referenced root is *retained*, not an
                // error. Returning Err here was the last post-commit
                // failure mode: phases 1-2b already gutted the tree, so a
                // supervised process (an exec child whose creator keeps a
                // cap to its root for teardown verification) could never
                // self-exit - the SYS_PROCESS_EXIT retry would find the same
                // live foreign reference every time and strand a zombie on
                // an empty CSpace. The retained object's slots are empty;
                // it is reclaimed once the supervisor's reference drops
                // (the exec reap pass revokes the cap; the orphan sweep is
                // the backstop). Deliberately NOT `mark_orphan_work` - a
                // live-referenced object is not reclaimable sweep work.
                // B-3: the latches are still released - no post-preflight
                // path may leave them held.
                space.release_preflight_latches(&latched);
                report.retained += 1;
            }
        }

        Ok(report)
    }

    /// §9.3/A-19-2 residual-rank free: drop the registry object and count
    /// it (rank 5). Used by the reclaim pass and the orphan sweep.
    /// REV-06: generation-authoritative — a stale handle is a no-op and
    /// never clears the recycled occupant.
    fn free_residual_object(
        &mut self,
        cap_type: CapType,
        handle: ObjectHandle,
        report: &mut DestroyCspaceReport,
    ) -> bool {
        if !self.slot_matches_handle(cap_type, handle) {
            return false;
        }
        let slot_idx = (handle.id - 1) as usize;
        match cap_type {
            CapType::CNode => {
                self.cnodes[slot_idx].object = None;
                report.cnodes += 1;
            }
            CapType::Endpoint => {
                // L07 revoke-drain: this free means the endpoint's last
                // live capability is gone — the object is permanently
                // unreachable, but threads can still be parked on it
                // (the parked waiters reference the OBJECT through the
                // intrusive queue, not a capability — `object_referenced`
                // deliberately does not count them). Fail every queued
                // sender and parked receiver with the typed
                // SYS_ERR_IPC_PEER_DEAD now, under this CAP_SPACE hold;
                // the generation-gated wakes ride PENDING_IPC_WAKES to
                // `drain_ipc_wakes` after the lock drops. Without this
                // step the waiters wedge on a dead letter forever.
                if let Some(endpoint) = self.endpoints[slot_idx].object.as_mut() {
                    let mut woken = PENDING_IPC_WAKES.lock();
                    endpoint.object_dead_drain(
                        crate::syscall::abi::SYS_ERR_IPC_PEER_DEAD,
                        &mut woken,
                    );
                }
                self.endpoints[slot_idx].object = None;
                report.endpoints += 1;
            }
            CapType::Notification => {
                // L07: same orphan rule — a parked `SYS_WAIT` arms no
                // timeout, so clearing the slot must unlink and wake its
                // waiters (they resume with an empty word; the dead cap
                // refuses their next wait at cptr lookup).
                if let Some(notification) = self.notifications[slot_idx].object.as_mut() {
                    let mut woken = PENDING_IPC_WAKES.lock();
                    notification.object_dead_drain(&mut woken);
                }
                self.notifications[slot_idx].object = None;
                report.notifications += 1;
            }
            _ => return false,
        }
        let _ = report.events.push((cap_type, handle.id, 5));
        true
    }

    /// A-19-2 terminal rank: free one `Untyped` object. R-19-2 §2.4
    /// clause 3: a live child names this untyped → the slot stays
    /// occupied (`untypeds_pinned`), the range is not freed. Otherwise the
    /// slot is cleared and a `PmmOwned` range returns to the PMM at its
    /// recorded order; `Foreign` provenance counts as a bounded, visible
    /// leak.
    /// REV-06: generation-authoritative — a stale handle is a no-op.
    fn free_untyped_object(
        &mut self,
        handle: ObjectHandle,
        report: &mut DestroyCspaceReport,
    ) -> bool {
        if !self.slot_matches_handle(CapType::Untyped, handle) {
            return false;
        }
        let obj_id = handle.id;
        let slot_idx = (obj_id - 1) as usize;
        let Some(slot) = self.untypeds.get(slot_idx) else {
            return false;
        };
        let Some(untyped) = slot.object.as_ref() else {
            return false;
        };
        let parent_ref = ParentRef::Untyped {
            index: obj_id as u16,
            generation: handle.generation,
        };
        if self.has_live_child_with_parent(parent_ref) {
            report.untypeds_pinned += 1;
            return false;
        }
        let (base, size_bits, provenance) =
            (untyped.base, untyped.size_bits(), untyped.provenance);
        let len = 1u64 << size_bits;
        self.untypeds[slot_idx].object = None;
        report.untypeds += 1;
        let _ = report.events.push((CapType::Untyped, obj_id, 6));
        match provenance {
            UntypedProvenance::PmmOwned { order } => {
                if crate::mm::pmm::PMM
                    .lock()
                    .free(base, order as usize)
                    .is_ok()
                {
                    report.phys_bytes_freed += len;
                } else {
                    report.untypeds_pinned += 1;
                }
            }
            UntypedProvenance::Foreign => {
                report.untypeds_pinned += 1;
            }
        }
        true
    }

    /// A-19-2 residual rank: free one `Frame`/`IoMem` registry object.
    /// A frame with DMA references stays; a `ParentRef::None` object with
    /// a recorded `pmm_order` returns its range to the PMM (carved objects
    /// are owned by their parent untyped).
    /// REV-06: generation-authoritative — a stale handle is a no-op.
    fn free_frame_object(
        &mut self,
        cap_type: CapType,
        handle: ObjectHandle,
        report: &mut DestroyCspaceReport,
    ) -> bool {
        if !self.slot_matches_handle(cap_type, handle) {
            return false;
        }
        let obj_id = handle.id;
        let slot_idx = (obj_id - 1) as usize;

        // REV-02 / ruling 9 — unmap-then-free: every recorded translation
        // is torn down BEFORE the slot clears; a translation that cannot
        // be removed retains the frame (never free under a live PTE/EPT
        // entry — fail-closed).
        if !self.unmap_frame_translations(handle) {
            return false;
        }

        let has_dma_ref = self
            .frames
            .get(slot_idx)
            .and_then(|f| f.object.as_ref())
            .map_or(false, |frame| frame.dma_ref_count > 0);
        if has_dma_ref {
            return false;
        }
        let Some(slot) = self.frames.get(slot_idx) else {
            return false;
        };
        let Some(frame) = slot.object.as_ref() else {
            return false;
        };
        let (phys, len, pmm_order, parent) = (
            frame.phys_base(),
            1u64 << frame.size_bits(),
            frame.pmm_order(),
            slot.parent,
        );
        self.frames[slot_idx].object = None;
        if cap_type == CapType::Frame {
            report.frames += 1;
        } else {
            report.iomems += 1;
        }
        let _ = report.events.push((cap_type, obj_id, 5));
        match parent {
            ParentRef::Untyped { .. } => {
                // Carved from an untyped: the parent owns the range.
            }
            ParentRef::None => {
                if let Some(order) = pmm_order {
                    if crate::mm::pmm::PMM.lock().free(phys, order as usize).is_ok() {
                        report.phys_bytes_freed += len;
                    }
                }
            }
        }
        true
    }

    /// REV-02 / ruling 9 — the frame cannot die while a live VSpace or
    /// GuestMemory still translates it. Before the slot clears:
    ///
    /// a) every recorded user-VSpace mapping is unmapped from its owning
    ///    address space (`unmap_page` removes the PTE and issues the
    ///    acknowledged invalidation; cross-CPU shootdown is the SMP gate,
    ///    G-19-2). A record naming an UNREGISTERED VSpace is unprovable —
    ///    the owner may still be live but untracked (C2-N1) — so the frame
    ///    is RETAINED and the dead owner's records are retired by
    ///    `destroy_vspace`'s `drop_dead_vspace_records` sweep instead.
    ///    `NotMapped` likewise means the translation is already absent.
    ///    A physical mismatch or a failed shootdown RETAINS the frame:
    ///    it is never freed under a live or unproven translation.
    ///
    /// b) every GuestMemory mapping whose `frame_ref` names this slot is
    ///    unmapped in its owning gmem. A dead gmem is not scanned — its
    ///    mappings die with the object; the reverse direction (a frame
    ///    must not die while a *live* gmem translates it) is the only
    ///    hazard.
    ///
    /// Returns false — retain — if a live translation could not be
    /// removed.
    fn unmap_frame_translations(&mut self, handle: ObjectHandle) -> bool {
        let obj_id = handle.id;
        let Some(frame) = self.frame_object(obj_id) else {
            return false;
        };
        let phys_base = frame.phys_base();
        let mut pending: heapless::Vec<FrameMapping, MAX_MAPPINGS> = heapless::Vec::new();
        for opt in frame.mappings().iter() {
            if let Some(m) = opt {
                if pending.push(*m).is_err() {
                    return false;
                }
            }
        }
        for &m in pending.iter() {
            // L13-2: the liveness check and the table walk below must be
            // atomic against a concurrent destroy — pin the record under
            // one CREATED_VSPACES hold. A refused pin means the VSpace is
            // unregistered (C2-N1: unprovable — the root may still belong
            // to a live VSpace that bypassed registration, in which case
            // the translation is live and freeing this frame would hand
            // its page back to the PMM under a valid PTE), mid-teardown
            // (the destroyer's own `drop_dead_vspace_records` sweep
            // retires this record), or pin-saturated — RETAIN in every
            // case and let the orphan drain retry.
            if !crate::mm::vmm::pin_vspace_walk(m.vspace_root) {
                return false;
            }
            let mut vmm = crate::mm::vmm::PageTableManager::new_for_process(m.vspace_root);
            // C2-N2: translate before unmap — a stale record naming a
            // live VSpace whose PML4 phys was recycled must not remove a
            // translation belonging to the NEW owner of that root. Only
            // a PTE that currently maps THIS frame's page is ours to
            // clear; anything else means the record no longer describes
            // reality and is dropped without touching the tables.
            let translated =
                vmm.translate(crate::mm::address::VirtAddr::new(m.user_vaddr));
            let acted = match translated {
                Some(p) if p == phys_base => Some(
                    vmm.unmap_page(crate::mm::address::VirtAddr::new(m.user_vaddr)),
                ),
                _ => None,
            };
            crate::mm::vmm::unpin_vspace_walk(m.vspace_root);
            match acted {
                Some(Ok(_)) | Some(Err(crate::mm::vmm::UnmapError::NotMapped)) | None => {
                    // PTE removed, already absent (NotMapped), or stale
                    // bookkeeping (translate hit nothing/other page).
                    if let Some(frame) = self.frame_object_mut(obj_id) {
                        frame.remove_mapping_exact(m);
                    }
                }
                Some(Err(crate::mm::vmm::UnmapError::ShootdownFailed(_))) => {
                    // R0.1D: shootdown unproven — the frame must not be
                    // reused while a stale translation may persist.
                    return false;
                }
            }
        }
        // (b) GuestMemory translations naming this frame's slot.
        for gmem_slot in self.gmems.iter_mut() {
            let Some(gmem) = gmem_slot.object.as_mut() else {
                continue;
            };
            let mut gpas: heapless::Vec<u64, { vm::MAX_GMEM_MAPPINGS }> = heapless::Vec::new();
            for &(gpa, frame_ref, _) in gmem.mappings.iter() {
                if frame_ref == obj_id && gpas.push(gpa).is_err() {
                    return false;
                }
            }
            for &gpa in gpas.iter() {
                if gmem.unmap_4k(gpa).is_err() {
                    return false;
                }
            }
        }
        true
    }

    /// R-19-3 §3.7: the single enumeration of every NON-capability reason
    /// an object must survive a reclaim. Checked by the orphan sweep and
    /// by the reclaim pass for candidates that bypassed the fail-closed
    /// preflights. Adding an object type forces the author past this
    /// question.
    /// REV-06: generation-authoritative — a stale handle names a dead
    /// instance; no pin question exists for it (callers gate the actual
    /// free on `slot_matches_handle` regardless).
    pub(crate) fn reclaim_pins(&self, cap_type: CapType, handle: ObjectHandle) -> Option<PinReason> {
        if !self.slot_matches_handle(cap_type, handle) {
            return None;
        }
        let obj_id = handle.id;
        match cap_type {
            // TCB lifecycle is scheduler-owned (A3); the cap system never
            // frees a Tcb object.
            CapType::Tcb => Some(PinReason::SchedulerManaged),
            CapType::Vcpu => {
                if self.any_thread_active_vcpu_is(obj_id) {
                    return Some(PinReason::VcpuInFlight);
                }
                let Some(vcpu) = self.vcpu_object(obj_id) else {
                    return None;
                };
                (!matches!(vcpu.latch.lock().run_state, vm::VcpuRunState::Parked))
                    .then_some(PinReason::VcpuInFlight)
            }
            CapType::Vm => {
                // A Vm's in-flight check covers every occupied entry of
                // its vcpu_table — `free_vm` would detach them.
                let Some(vm_obj) = self.vm_object(obj_id) else {
                    return None;
                };
                for &vcpu_id in vm_obj.vcpu_table.iter().flatten() {
                    if self.any_thread_active_vcpu_is(vcpu_id) {
                        return Some(PinReason::VcpuInFlight);
                    }
                    if let Some(vcpu) = self.vcpu_object(vcpu_id) {
                        if !matches!(vcpu.latch.lock().run_state, vm::VcpuRunState::Parked) {
                            return Some(PinReason::VcpuInFlight);
                        }
                    }
                }
                None
            }
            CapType::DmaDomain => {
                // A-16-5: only `Quiesced` (or `Quarantined` with
                // `containment_confirmed`) is teardown-eligible; anything
                // else is retained for the 19.9 kernel-initiated quiesce.
                let Some(domain) = self.dma_domain_object(obj_id) else {
                    return None;
                };
                match domain.lifecycle {
                    crate::dma_domain::DmaDomainLifecycle::Quiesced => None,
                    crate::dma_domain::DmaDomainLifecycle::Quarantined
                        if domain.containment_confirmed =>
                    {
                        None
                    }
                    _ => Some(PinReason::DomainNotEligible),
                }
            }
            CapType::GuestMemory => {
                // A gmem's liveness is established by the Vm OBJECT that
                // owns it (`vm.gmem_id`), not only by capabilities — an
                // orphan gmem cap does not mean the gmem is dead.
                self.vms
                    .iter()
                    .any(|slot| {
                        slot.object
                            .as_ref()
                            .map_or(false, |vm_obj| vm_obj.gmem_id == obj_id)
                    })
                    .then_some(PinReason::GmemOwnedByLiveVm)
            }
            CapType::Frame | CapType::IoMem => {
                let Some(frame) = self.frame_object(obj_id) else {
                    return None;
                };
                (frame.dma_ref_count > 0).then_some(PinReason::DmaRefCount)
            }
            CapType::Untyped => {
                let Some(slot) = Self::slot(&self.untypeds, obj_id) else {
                    return None;
                };
                if slot.object.is_none() {
                    return None;
                }
                self.has_live_child_with_parent(ParentRef::Untyped {
                    index: obj_id as u16,
                    generation: slot.generation,
                })
                .then_some(PinReason::UntypedChildren)
            }
            CapType::CNode => {
                // §3.11.2: a CNode that is still some thread's cspace_root
                // is live even when no capability names it — the TCB
                // holds the root directly, outside the cap graph.
                // REV-06: the stored root cap carries `object_gen`; the
                // match must be generation-exact.
                for idx in 0..crate::sched::scheduler::MAX_THREADS {
                    let is_root = crate::sched::scheduler::with_tcb_mut(idx, |tcb| {
                        tcb.cspace_root
                            .as_ref()
                            .map_or(false, |root| {
                                root.object_ref == obj_id
                                    && root.object_gen == handle.generation
                            })
                    });
                    if is_root == Some(true) {
                        return Some(PinReason::CspaceRoot);
                    }
                }
                None
            }
            _ => None,
        }
    }

    /// R-19-3 §3.7: free one orphan object through the same helper the
    /// ranked pass uses. Callers have already checked `object_referenced`
    /// and `reclaim_pins`.
    fn free_orphan(
        &mut self,
        cap_type: CapType,
        handle: ObjectHandle,
        report: &mut DestroyCspaceReport,
    ) -> bool {
        match cap_type {
            CapType::Vcpu => self.free_vcpu(handle, report, 1),
            CapType::Vm => self.free_vm(handle, report),
            CapType::DmaDomain => self.free_dma_domain(handle, report),
            CapType::GuestMemory => self.free_gmem(handle, report),
            CapType::CNode | CapType::Endpoint | CapType::Notification => {
                self.free_residual_object(cap_type, handle, report)
            }
            CapType::Frame | CapType::IoMem => self.free_frame_object(cap_type, handle, report),
            CapType::Untyped => self.free_untyped_object(handle, report),
            _ => false,
        }
    }

    /// R-19-3 §3.7: map a flat cursor position to the occupied registry
    /// slot it names, with the slot's live generation. Frame and IoMem
    /// share the `frames` table — the slot is classified by whether its
    /// object sits in usable RAM, the same rule `retype_into_slot` applies.
    fn occupied_slot_at(&self, flat: usize) -> Option<(CapType, ObjectHandle)> {
        let mut off = flat;
        macro_rules! probe {
            ($table:ident, $ty:expr) => {{
                if off < self.$table.len() {
                    let slot = &self.$table[off];
                    if slot.object.is_some() {
                        return Some((
                            $ty,
                            ObjectHandle {
                                id: (off + 1) as u64,
                                generation: slot.generation,
                            },
                        ));
                    }
                    return None;
                }
                off -= self.$table.len();
            }};
        }
        probe!(cnodes, CapType::CNode);
        probe!(untypeds, CapType::Untyped);
        probe!(endpoints, CapType::Endpoint);
        probe!(notifications, CapType::Notification);
        probe!(tcbs, CapType::Tcb);
        probe!(vms, CapType::Vm);
        probe!(vcpus, CapType::Vcpu);
        probe!(gmems, CapType::GuestMemory);
        probe!(dma_domains, CapType::DmaDomain);
        if off < self.frames.len() {
            let slot = &self.frames[off];
            let frame = slot.object.as_ref()?;
            let ty = if is_address_in_usable_ram(
                frame.phys_base().as_u64(),
                1u64 << frame.size_bits(),
            ) {
                CapType::Frame
            } else {
                CapType::IoMem
            };
            return Some((
                ty,
                ObjectHandle {
                    id: (off + 1) as u64,
                    generation: slot.generation,
                },
            ));
        }
        None
    }

    /// R-19-3 §3.7: bounded orphan sweep — reclaims registry objects that
    /// lost their last valid capability without a reclaim trigger seeing
    /// them (F-4 alloc-then-fail, F-7 IoMem residual, pinned untypeds).
    ///
    /// Walks `budget` registry slots per call from a persistent wrapping
    /// cursor, so cost per invocation is O(budget), not O(registry). For
    /// each occupied slot the sweep requires ALL of: no live cap names the
    /// object (generation-exact `object_referenced`), no `reclaim_pins`
    /// pin — then frees it through the same helpers the ranked pass uses.
    /// Runs from the destroy path for now; the dedicated drain point is
    /// 19.9.
    pub(crate) fn orphan_sweep(&mut self, budget: usize) -> OrphanReport {
        let mut report = OrphanReport::default();
        let mut inner = DestroyCspaceReport::empty();
        let mut pos = self.orphan_cursor;
        let mut visited = 0usize;
        // A budget above the registry size covers every slot exactly once —
        // the cursor wraps but the call does not re-walk.
        while visited < budget && visited < REGISTRY_SLOTS_TOTAL {
            visited += 1;
            let at = pos;
            pos = if pos + 1 == REGISTRY_SLOTS_TOTAL {
                0
            } else {
                pos + 1
            };
            let Some((cap_type, handle)) = self.occupied_slot_at(at) else {
                continue;
            };
            report.scanned += 1;
            if self.object_referenced(cap_type, handle) {
                continue;
            }
            if let Some(pin) = self.reclaim_pins(cap_type, handle) {
                report.pinned += 1;
                match pin {
                    // §3.5: a pinned domain that needs kernel quiesce
                    // joins the deferred queue — the sweep and the pass
                    // feed it alike. A refused enqueue is live deferred
                    // work (the flag was set inside the enqueue).
                    PinReason::DomainNotEligible => {
                        if enqueue_pending_reclaim(handle, pin)
                            == EnqueueOutcome::CapacityRefused
                        {
                            report.retained += 1;
                        }
                    }
                    // SchedulerManaged is owned by the scheduler — never
                    // cap-reclaim work, so it does not flag orphan work.
                    PinReason::SchedulerManaged => {}
                    // REV-03: any other retention is deferred orphan
                    // work — the flag stays visible for the next drain.
                    _ => {
                        mark_orphan_work();
                        report.retained += 1;
                    }
                }
                continue;
            }
            if self.free_orphan(cap_type, handle, &mut inner) {
                report.freed += 1;
            } else {
                // REV-03/REV-09: a refused free is live deferred work —
                // flagged and counted so a clean revolution is honest.
                mark_orphan_work();
                report.retained += 1;
            }
        }
        self.orphan_cursor = pos;
        report.visited = visited;
        report
    }
}

/// B-4 (§9.4/A3): `SYS_PROCESS_EXIT` sibling gate.
///
/// The CSpace root is the object being destroyed, so the sibling scan must
/// key on `cspace_root` as well as `vspace_root`: a thread sharing this
/// CSpace on a different VSpace must still be stopped before the CSpace is
/// torn down.  Each shared-root sibling is passed to
/// `scheduler::delete_thread`; a sibling that cannot be stopped refuses the
/// whole exit fail-closed.  Called with no `CAP_SPACE` held.
pub(crate) fn process_exit_shared_sibling_gate(
    self_idx: usize,
    own_cspace: u64,
    own_vspace: PhysAddr,
) -> Result<(), &'static str> {
    let mut sibling_running = false;
    for idx in 0..crate::sched::scheduler::MAX_THREADS {
        if idx == self_idx {
            continue;
        }
        let shares = crate::sched::scheduler::with_tcb_mut(idx, |tcb| {
            (
                tcb.vspace_root == own_vspace,
                tcb.cspace_root.as_ref().map(|cap| cap.object_ref) == Some(own_cspace),
            )
        })
        .map(|(vs_match, cs_match)| vs_match || cs_match)
        .unwrap_or(false);
        if shares && crate::sched::scheduler::delete_thread(idx).is_err() {
            sibling_running = true;
        }
    }
    if sibling_running {
        Err("sibling still running")
    } else {
        Ok(())
    }
}

/// L13-T1: does `root_id` still name a live CNode object? Used by the
/// VSpace orphan sweep to detect records whose owning CSpace was
/// destroyed without a matching `destroy_vspace`.
///
/// L13-6: generation-exact owner liveness — true only while `owner`
/// (the `(id, generation)` pair stamped at attribution) still names the
/// live CNode instance. Registry-slot reuse bumps the generation
/// (`alloc_object`), so a recycled root id cannot keep a dead owner's
/// stamp alive: the residual bare-id deferral is closed — orphans are
/// reclaimed on their true owner's death, never deferred to a slot
/// re-occupant's teardown and never torn down under a live one (the
/// stamped pair can only equal the instance that was attributed).
pub fn cspace_root_live(owner: ObjectHandle) -> bool {
    CAP_SPACE.lock().slot_matches_handle(CapType::CNode, owner)
}

/// Global `destroy_cspace` wrapper — used by `SYS_PROCESS_EXIT` and the A2
/// bringup self-test.
/// REV-01: destroying a CSpace requires the retained root `Capability` —
/// `cap_usable` revalidates the exact live instance inside the destroy's
/// own hold, so a stale/recycled root id can never tear down the wrong
/// CNode.
///
/// L13-T1: on success the dead root may still own `CREATED_VSPACES`
/// records (threads killed by `SYS_TCB_DELETE`, cross-VSpace siblings
/// deleted by the exit gate). The orphan sweep runs after CAP_SPACE is
/// released — `destroy_vspace` re-enters it via `cap_owns_phys` —
/// reclaiming every dead-owner, unreferenced VSpace immediately.
pub fn destroy_cspace(root: &Capability) -> Result<DestroyCspaceReport, &'static str> {
    let result = {
        let mut space = CAP_SPACE.lock();
        // F-L14-1: a live non-CNode root is refused before its
        // object_ref is walked as a CNode id (`require_live_cnode_root`).
        space
            .require_live_cnode_root(root)
            .and_then(|()| space.destroy_cspace(root.object_ref))
    };
    // L07 revoke-drain: waiters stamped by endpoint/notification
    // teardown during the destroy wake only after CAP_SPACE drops —
    // on the error path too (a partial destroy still owes them).
    drain_ipc_wakes();
    let report = result?;
    let _ = crate::mm::vmm::sweep_dead_owner_vspaces();
    // L13-2: dead-owner IRQ bindings ride the same drain point.
    let _ = crate::syscall::abi::sweep_dead_irq_bindings();
    // L13-4: dead-owner virtio device entries ride the same drain point.
    #[cfg(any(feature = "virtio", test))]
    let _ = crate::virtio::handoff::sweep_dead_virtio_devices();
    Ok(report)
}

/// LANE-03: self-exit destroy entry for `SYS_PROCESS_EXIT` — teardown
/// identical to `destroy_cspace`, except a root CNode still referenced
/// by a foreign cap (the supervisor's mint root) is retained instead of
/// refusing the whole exit. Same dead-owner/IRQ/virtio drain points.
pub fn destroy_cspace_self_exit(root: &Capability) -> Result<DestroyCspaceReport, &'static str> {
    let result = {
        let mut space = CAP_SPACE.lock();
        // F-L14-1: a live non-CNode root is refused before its
        // object_ref is walked as a CNode id (`require_live_cnode_root`).
        space
            .require_live_cnode_root(root)
            .and_then(|()| space.destroy_cspace_self_exit(root.object_ref))
    };
    // L07 revoke-drain: the self-exit teardown funnels through the same
    // `destroy_cspace_inner`/`orphan_sweep` frees — waiters stamped on a
    // dying endpoint/notification wake only after CAP_SPACE drops, on
    // the error path too (a partial destroy still owes them). Without
    // this drain a `SYS_PROCESS_EXIT` that frees a served endpoint would
    // wedge its parked callers on a dead letter.
    drain_ipc_wakes();
    let report = result?;
    let _ = crate::mm::vmm::sweep_dead_owner_vspaces();
    // L13-2: dead-owner IRQ bindings ride the same drain point.
    let _ = crate::syscall::abi::sweep_dead_irq_bindings();
    // L13-4: dead-owner virtio device entries ride the same drain point.
    #[cfg(any(feature = "virtio", test))]
    let _ = crate::virtio::handoff::sweep_dead_virtio_devices();
    Ok(report)
}

/// REV-01: handle-only destroy entry for kernel-owned roots (spawn
/// bookkeeping retains an `ObjectHandle`, not a cap). Generation-exact
/// inside the hold — a recycled slot is never torn down.
///
/// L13-T1: same orphan sweep as `destroy_cspace` — this is the
/// supervisor/component-teardown entry, the path that most often leaves
/// owner-dead VSpaces behind.
pub fn destroy_cspace_handle(root: ObjectHandle) -> Result<DestroyCspaceReport, &'static str> {
    let report = {
        let mut space = CAP_SPACE.lock();
        if !space.slot_matches_handle(CapType::CNode, root) {
            return Err("CSpace root is dead or recycled");
        }
        space.destroy_cspace(root.id)
    };
    // L07 revoke-drain: wake waiters stamped by endpoint/notification
    // teardown during the destroy — drained before the error propagates,
    // a partial destroy still owes its stamped waiters a wake.
    drain_ipc_wakes();
    let report = report?;
    let _ = crate::mm::vmm::sweep_dead_owner_vspaces();
    // L13-2: dead-owner IRQ bindings ride the same drain point.
    let _ = crate::syscall::abi::sweep_dead_irq_bindings();
    // L13-4: dead-owner virtio device entries ride the same drain point.
    #[cfg(any(feature = "virtio", test))]
    let _ = crate::virtio::handoff::sweep_dead_virtio_devices();
    Ok(report)
}

/// §9.8.3 scope: Vm-family and DmaDomain object types.  These object
/// types are CDT-scoped: a free must count only valid, non-revoked
/// capability references.
const fn is_cdt_scoped_object(cap_type: CapType) -> bool {
    matches!(
        cap_type,
        CapType::Vm | CapType::Vcpu | CapType::GuestMemory | CapType::DmaDomain
    )
}

impl CapabilitySpace {
    /// REV-06: authoritative identity — the registry slot holds exactly the
    /// instance `handle` names (occupied, same generation). Every preflight,
    /// pin, reference, and free decision on a reclaim candidate passes this
    /// gate; a stale handle is a no-op and never touches the recycled
    /// occupant at the same index.
    fn slot_matches_handle(&self, cap_type: CapType, handle: ObjectHandle) -> bool {
        fn matches<T>(table: &[RegistrySlot<T>], handle: ObjectHandle) -> bool {
            match CapabilitySpace::slot(table, handle.id) {
                Some(slot) => slot.object.is_some() && slot.generation == handle.generation,
                None => false,
            }
        }
        match cap_type.registry_table() {
            Some(TableId::CNode) => matches(&self.cnodes, handle),
            Some(TableId::Untyped) => matches(&self.untypeds, handle),
            Some(TableId::Endpoint) => matches(&self.endpoints, handle),
            Some(TableId::Notification) => matches(&self.notifications, handle),
            Some(TableId::Tcb) => matches(&self.tcbs, handle),
            Some(TableId::Frame) => matches(&self.frames, handle),
            Some(TableId::Vm) => matches(&self.vms, handle),
            Some(TableId::Vcpu) => matches(&self.vcpus, handle),
            Some(TableId::Gmem) => matches(&self.gmems, handle),
            Some(TableId::DmaDomain) => matches(&self.dma_domains, handle),
            None => false,
        }
    }

    /// REV-06: the authoritative handle for the live instance at `id`
    /// (occupied slots only). Used to upgrade a bare id — e.g. the destroy
    /// path's root CNode — into the generation-exact form the reclaim
    /// machinery consumes.
    fn live_handle(&self, cap_type: CapType, id: u64) -> Option<ObjectHandle> {
        let generation = self.registry_live_generation(cap_type, id)?;
        Some(ObjectHandle { id, generation })
    }

    /// L13-6: resolve a bare CSpace-root id into the generation-exact
    /// `ObjectHandle` the owner-attribution sites stamp. The slot
    /// generation is sampled inside the caller's CAP_SPACE hold, so the
    /// stamp names the exact instance the caller resolved — a recycled
    /// id can never alias a stamp into the newer occupant's epoch.
    ///
    /// A dead/absent root keeps its id with `GEN_NONE` — a stamp no
    /// live instance can ever equal (allocation always assigns
    /// generation >= 1), so it reads dead to `cspace_root_live` and
    /// fails every owner-equality gate rather than minting an
    /// unattributed record that would leak past the sweeps.
    fn cspace_root_stamp(&self, root_id: u64) -> ObjectHandle {
        if root_id == 0 {
            return OWNER_ROOT_NONE;
        }
        self.live_handle(CapType::CNode, root_id)
            .unwrap_or(ObjectHandle {
                id: root_id,
                generation: GEN_NONE,
            })
    }

    /// True when any cnode in the registry still holds a *live* capability
    /// of the given type referencing `handle` (read-only registry scan).
    /// R-19-1: the check is the full identity triple (table, index,
    /// generation) plus `cap_edge_valid`, so dead caps can no longer keep
    /// an object pinned. REV-06: a stale handle can never be "referenced" —
    /// a live cap always names the current generation.
    pub(crate) fn object_referenced(&self, cap_type: CapType, handle: ObjectHandle) -> bool {
        if !self.slot_matches_handle(cap_type, handle) {
            return false;
        }
        self.live_cap_names_object(cap_type, handle)
    }

    /// F-10: "does any registry CNode slot hold a `cap_type` cap naming
    /// `handle.id` whose object is live and whose CDT edge is valid" — the
    /// predicate both reference checks share. Exact in every case; the
    /// CNode-pool object prefilter only short-cuts it:
    ///   * empty bucket → no slot names the object → `false` (what the
    ///     scan would return) in O(1) — the common case right after a
    ///     revoke removed an object's last cap;
    ///   * bucket hint whose slot (inside a registry CNode) satisfies the
    ///     full predicate → `true` (the scan would find at least that one);
    ///   * otherwise the original O(all slots) scan.
    fn live_cap_names_object(&self, cap_type: CapType, handle: ObjectHandle) -> bool {
        // Host equivalence suite: the forced reference mode is the
        // original scan, prefilter off.
        let probe = if f10_force_full_sweep() {
            Some(None)
        } else {
            super::cnode::object_index_probe(cap_type as u8, handle.id)
        };
        let Some(hint) = probe else {
            F10_REF_PROBE_EMPTY.fetch_add(1, Ordering::Relaxed);
            return false;
        };
        let cdt = CDT.lock();
        let qualifies = |cap: &Capability| {
            cap.cap_type == cap_type
                && cap.object_ref == handle.id
                && self.cap_names_live_object(cap)
                && Self::cap_edge_valid_with(cap, &cdt)
        };
        if let Some(at) = hint {
            let in_registry = self.cnodes.iter().any(|slot| {
                slot.object.as_ref().is_some_and(|cn| {
                    let start = cn.pool_index();
                    (at as usize) >= start && (at as usize) < start + cn.num_slots()
                })
            });
            if in_registry && super::cnode::pool_slot_cap(at).is_some_and(|cap| qualifies(&cap)) {
                F10_REF_PROBE_HINT.fetch_add(1, Ordering::Relaxed);
                return true;
            }
        }
        F10_REF_PROBE_SCAN.fetch_add(1, Ordering::Relaxed);
        for slot in self.cnodes.iter() {
            let Some(cnode) = slot.object.as_ref() else {
                continue;
            };
            let slots = cnode.num_slots();
            for i in 0..slots {
                if let Some(cap) = cnode.get(i) {
                    if qualifies(&cap) {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// §9.8.3: for Vm-family objects the reference predicate counts only
    /// caps whose CDT node is still valid.  Foreign revoked-but-unswept
    /// slots must not defer a rank-ordered free.
    pub(crate) fn object_referenced_valid(
        &self,
        cap_type: CapType,
        handle: ObjectHandle,
    ) -> bool {
        if !is_cdt_scoped_object(cap_type) {
            return self.object_referenced(cap_type, handle);
        }
        if !self.slot_matches_handle(cap_type, handle) {
            return false;
        }
        self.live_cap_names_object(cap_type, handle)
    }

    /// §9.3 teardown rank for a Vm-family and DmaDomain object.  Lower
    /// numbers free earlier.  Non-Vm-family, non-DmaDomain, and unknown
    /// types are returned as `None` and handled by the residual pass.
    /// R0.6 §3.1: `Vcpu → Vm → DmaDomain → GuestMemory → residual`.
    fn teardown_rank(cap_type: CapType) -> Option<u8> {
        match cap_type {
            CapType::Vcpu => Some(1),
            CapType::Vm => Some(2),
            CapType::DmaDomain => Some(3),
            CapType::GuestMemory => Some(4),
            CapType::Untyped => Some(6),
            _ => None,
        }
    }

    /// R-19-2 §2.4 clause 3: true if any live registry slot names `parent`
    /// as its source untyped. This is the authoritative scan; no child
    /// counter is kept (DESIGN §2.2).
    fn has_live_child_with_parent(&self, parent: ParentRef) -> bool {
        self.cnodes.iter().any(|s| s.has_parent(parent))
            || self.untypeds.iter().any(|s| s.has_parent(parent))
            || self.endpoints.iter().any(|s| s.has_parent(parent))
            || self.notifications.iter().any(|s| s.has_parent(parent))
            || self.tcbs.iter().any(|s| s.has_parent(parent))
            || self.frames.iter().any(|s| s.has_parent(parent))
            || self.vms.iter().any(|s| s.has_parent(parent))
            || self.vcpus.iter().any(|s| s.has_parent(parent))
            || self.gmems.iter().any(|s| s.has_parent(parent))
            || self.dma_domains.iter().any(|s| s.has_parent(parent))
    }

    /// LANE-09: reclaim every capless object still parent-stamped on
    /// `parent` — the reset gate's collect-the-garbage pass. Caps that
    /// died inside a revoked CNode drop their objects into the
    /// unreferenced set without any per-cap free attempt (and without
    /// arming the global orphan sweep), so a busy verdict taken before
    /// this pass would report collectable garbage as live children.
    ///
    /// Ordering is dependency-aware: child CNodes free first so the
    /// caps they held die before the objects they name are probed;
    /// frames/IoMem run last so a freed CNode's contained frame caps
    /// are already gone. Referenced or pinned objects are left alone —
    /// they keep `has_live_child_with_parent` true and the gate stays
    /// honestly busy. Runs under CAP_SPACE; bounded by the registry.
    fn reclaim_untyped_children(&mut self, parent: ParentRef) -> usize {
        let mut freed = 0usize;
        macro_rules! pass {
            ($table:ident, $ty:expr) => {{
                for idx in 0..self.$table.len() {
                    let handle = {
                        let slot = &self.$table[idx];
                        if !slot.has_parent(parent) {
                            continue;
                        }
                        ObjectHandle {
                            id: (idx + 1) as u64,
                            generation: slot.generation,
                        }
                    };
                    if self.object_referenced($ty, handle) {
                        continue;
                    }
                    if self.reclaim_pins($ty, handle).is_some() {
                        continue;
                    }
                    let mut report = DestroyCspaceReport::empty();
                    if self.free_orphan($ty, handle, &mut report) {
                        freed += 1;
                    }
                }
            }};
        }
        pass!(cnodes, CapType::CNode);
        pass!(untypeds, CapType::Untyped);
        pass!(endpoints, CapType::Endpoint);
        pass!(notifications, CapType::Notification);
        // TCBs are deliberately skipped: scheduler-pinned objects must
        // never be freed by pool reclaim — a TCB parented to the pool
        // keeps the gate busy (which is why mortal TCBs carve off-pool).
        // Frames and IoMem share the `frames` table — each occupied slot
        // must be classified by whether its object sits in usable RAM
        // (the `occupied_slot_at` rule): an IoMem-typed reference probe
        // on a Frame object would see "no caps" and free a REFERENCED
        // frame, and vice-versa.
        for idx in 0..self.frames.len() {
            let (handle, ty) = {
                let slot = &self.frames[idx];
                if !slot.has_parent(parent) {
                    continue;
                }
                let Some(frame) = slot.object.as_ref() else {
                    continue;
                };
                let ty = if is_address_in_usable_ram(
                    frame.phys_base().as_u64(),
                    1u64 << frame.size_bits(),
                ) {
                    CapType::Frame
                } else {
                    CapType::IoMem
                };
                (
                    ObjectHandle {
                        id: (idx + 1) as u64,
                        generation: slot.generation,
                    },
                    ty,
                )
            };
            if self.object_referenced(ty, handle) {
                continue;
            }
            if self.reclaim_pins(ty, handle).is_some() {
                continue;
            }
            let mut report = DestroyCspaceReport::empty();
            if self.free_orphan(ty, handle, &mut report) {
                freed += 1;
            }
        }
        pass!(vms, CapType::Vm);
        pass!(vcpus, CapType::Vcpu);
        pass!(gmems, CapType::GuestMemory);
        pass!(dma_domains, CapType::DmaDomain);
        freed
    }

    /// B-4: the `prepare → run` window leaves `run_state == Parked` while
    /// the runner already holds raw object pointers; the runner's
    /// `active_vcpu` marker identifies that window.  Scan the thread table
    /// for a vCPU whose runner is marked.
    fn any_thread_active_vcpu_is(&self, vcpu_id: u64) -> bool {
        for idx in 0..crate::sched::scheduler::MAX_THREADS {
            if let Some(marker) = crate::sched::scheduler::with_tcb_mut(idx, |tcb| {
                tcb.active_vcpu.load(Ordering::Acquire)
            }) {
                if marker == vcpu_id {
                    return true;
                }
            }
        }
        false
    }

    /// §9.4: release all `dying` latches taken by `park_preflight`.
    fn release_preflight_latches(&mut self, latched: &heapless::Vec<u64, 256>) {
        for &id in latched.iter() {
            if let Some(v) = self.vcpu_object_mut(id) {
                v.latch.lock().dying = false;
            }
        }
    }

    /// §9.4 phase-2.5 park gate: for every `Vm` candidate and every
    /// standalone `Vcpu` candidate, take the vCPU's object lock and refuse
    /// if `run_state` is `Entered` or if a runner's `active_vcpu` is bound
    /// to it.  Otherwise set `dying = true` and record the vCPU id so latches
    /// can be released on failure/skip.
    ///
    /// Lock order: `CAP_SPACE` → `vCPU latch`.  No reverse order.
    /// REV-06: a stale candidate is skipped — it names a dead instance and
    /// must never refuse a pass on the recycled occupant's account.
    fn park_preflight(
        &mut self,
        candidates: &heapless::Vec<(CapType, ObjectHandle), 256>,
    ) -> Result<heapless::Vec<u64, 256>, &'static str> {
        let mut latched: heapless::Vec<u64, 256> = heapless::Vec::new();
        let mut vm_ids: heapless::Vec<u64, 64> = heapless::Vec::new();

        for &(cap_type, handle) in candidates.iter() {
            if cap_type == CapType::Vm && self.slot_matches_handle(cap_type, handle) {
                vm_ids.push(handle.id).map_err(|_| "vm id set overflow")?;
            }
        }

        // First, visit every occupied vCPU of each Vm candidate.
        for &(cap_type, handle) in candidates.iter() {
            if cap_type != CapType::Vm {
                continue;
            }
            if !self.slot_matches_handle(cap_type, handle) {
                continue;
            }
            let obj_id = handle.id;
            let vcpu_ids = if let Some(vm) = self.vm_object(obj_id) {
                let mut ids: heapless::Vec<u64, { vm::MAX_VCPUS_PER_VM }> = heapless::Vec::new();
                for &opt in vm.vcpu_table.iter().flatten() {
                    if ids.push(opt).is_err() {
                        self.release_preflight_latches(&latched);
                        return Err("vm vcpu table overflow in park gate");
                    }
                }
                ids
            } else {
                continue;
            };
            for &opt in vcpu_ids.iter() {
                // B-4: the prepare→run window leaves `run_state == Parked`
                // while the runner already holds raw object pointers.  The
                // runner's `active_vcpu` identifies that window; it must be
                // checked before the latch (the runner does not hold
                // CAP_SPACE once prepare returns).
                if self.any_thread_active_vcpu_is(opt) {
                    self.release_preflight_latches(&latched);
                    return Err(
                        "Vm-family teardown refused: vCPU runner in flight (prepare window)",
                    );
                }
                let Some(vcpu) = self.vcpu_object_mut(opt) else {
                    continue;
                };
                let mut latch = vcpu.latch.lock();
                if !matches!(latch.run_state, vm::VcpuRunState::Parked) {
                    // Refuse: a vCPU is in flight.  Undo all latches set so far.
                    drop(latch);
                    self.release_preflight_latches(&latched);
                    return Err("Vm-family teardown refused: vCPU still in flight (park it first)");
                }
                latch.dying = true;
                drop(latch);
                if latched.push(opt).is_err() {
                    self.release_preflight_latches(&latched);
                    return Err("latch set overflow");
                }
            }
        }

        // Then, visit standalone Vcpu candidates (their Vm is not a candidate).
        for &(cap_type, handle) in candidates.iter() {
            if cap_type != CapType::Vcpu {
                continue;
            }
            if !self.slot_matches_handle(cap_type, handle) {
                continue;
            }
            let obj_id = handle.id;
            // B-4: same prepare→run window as the Vm-owned path.  The
            // `active_vcpu` scan is latch-free, so it runs before the vCPU
            // lock is taken.
            if self.any_thread_active_vcpu_is(obj_id) {
                self.release_preflight_latches(&latched);
                return Err("Vm-family teardown refused: vCPU runner in flight (prepare window)");
            }
            let Some(vcpu) = self.vcpu_object_mut(obj_id) else {
                continue;
            };
            if vm_ids.iter().any(|&vm_id| vm_id == vcpu.vm_id) {
                // Already gated through the Vm candidate above.
                continue;
            }
            let mut latch = vcpu.latch.lock();
            if !matches!(latch.run_state, vm::VcpuRunState::Parked) {
                drop(latch);
                self.release_preflight_latches(&latched);
                return Err("Vm-family teardown refused: vCPU still in flight (park it first)");
            }
            latch.dying = true;
            drop(latch);
            if latched.push(obj_id).is_err() {
                self.release_preflight_latches(&latched);
                return Err("latch set overflow");
            }
        }

        Ok(latched)
    }

    /// §9.4/§9.6: free one `Vcpu` object.  Runs `Vcpu::detach` for the
    /// backend, clears the owning `Vm`'s `vcpu_table` entry, and removes
    /// the object from the registry.  Backend failures follow the §9.6
    /// quarantine rule: the object entry STAYS in the registry — a
    /// visible, bounded leak — because freeing a vCPU whose VMCS/VMCB may
    /// still be current is the UAF shape this protocol exists to prevent.
    ///
    /// Returns `true` when the object was freed or was already absent;
    /// `false` when it was kept live (quarantined).
    /// REV-06: generation-authoritative — a stale handle is a no-op.
    fn free_vcpu(
        &mut self,
        handle: ObjectHandle,
        report: &mut DestroyCspaceReport,
        rank: u8,
    ) -> bool {
        if !self.slot_matches_handle(CapType::Vcpu, handle) {
            return false;
        }
        let vcpu_id = handle.id;
        let (vm_id, table_slot) = if let Some(vcpu) = self.vcpu_object_mut(vcpu_id) {
            (vcpu.vm_id, vcpu.table_slot)
        } else {
            crate::serial_println!("[TEARDOWN] vCPU {} not found in registry", vcpu_id);
            report.quarantined += 1;
            return true;
        };

        if let Some(vcpu) = self.vcpu_object_mut(vcpu_id) {
            // §9.4 precondition: `detach` requires the dying latch.  The
            // reclaim pass's park gate sets it; the orphan sweep's pin
            // check already established `Parked` with no runner — set it
            // here so both paths share this helper.
            vcpu.latch.lock().dying = true;
            if let Err(reason) = vcpu.detach() {
                crate::serial_println!("[TEARDOWN] vCPU {} quarantined: {}", vcpu_id, reason);
                report.quarantined += 1;
                // §9.6 failure rule: the object stays — registry entry and
                // owner table slot both remain, so the live state is not
                // freed out from under a possibly-current CPU.
                return false;
            }
        }

        // §9.5/lane04: an SVM vCPU carried a guest ASID — record it on
        // the owning `GuestMemory` BEFORE the vCPU object leaves the
        // registry so the rank-4 NPT flush can scrub it even after the
        // `Vm` is gone, and mark it retired in the global allocator
        // (uncommitted ⇒ never re-issued).
        #[cfg(feature = "hypervisor-svm")]
        {
            let retired = self.vcpu_object(vcpu_id).and_then(|vcpu| {
                if let crate::vm::VcpuBackendState::Svm { asid, .. } = &vcpu.backend_state {
                    Some(*asid)
                } else {
                    None
                }
            });
            if let Some(asid) = retired {
                let gmem_id = self.vm_object(vm_id).map(|vm| vm.gmem_id);
                if let Some(gmem_id) = gmem_id {
                    if let Some(gmem) = self.gmem_object_mut(gmem_id) {
                        let _ = gmem.retired_asids.push(asid);
                        let mask = gmem
                            .flush_cpu_mask
                            .load(core::sync::atomic::Ordering::Acquire);
                        crate::vm::retire_asid(asid, mask);
                    }
                }
            }
        }

        // Clear the owning Vm's table slot if the Vm is still in the registry.
        if let Some(vm) = self.vm_object_mut(vm_id) {
            if vm.vcpu_table.get(table_slot) == Some(&Some(vcpu_id)) {
                vm.vcpu_table[table_slot] = None;
            }
        }

        self.vcpus[(vcpu_id - 1) as usize].object = None;
        report.vcpus_freed += 1;
        let _ = report.events.push((CapType::Vcpu, vcpu_id, rank));
        true
    }

    /// §9.3/§9.6: free one `Vm` object.  Detaches every occupied vCPU entry
    /// in its `vcpu_table` (same per-entry code path as rank-1), copies the
    /// run-CPU history to its `GuestMemory`, then drops the `Vm`.  If any
    /// table entry survives detach (quarantined), the `Vm`'s §9.6
    /// obligation is not complete — the `Vm` itself is kept in the
    /// registry so the live child's owner link stays auditable.
    /// REV-06: generation-authoritative — a stale handle is a no-op.
    fn free_vm(&mut self, handle: ObjectHandle, report: &mut DestroyCspaceReport) -> bool {
        if !self.slot_matches_handle(CapType::Vm, handle) {
            return false;
        }
        let vm_id = handle.id;
        let (vcpu_ids, gmem_id, run_cpu_mask) = if let Some(vm) = self.vm_object_mut(vm_id) {
            (
                vm.vcpu_table,
                vm.gmem_id,
                vm.run_cpu_mask.load(core::sync::atomic::Ordering::Acquire),
            )
        } else {
            crate::serial_println!("[TEARDOWN] Vm {} not found in registry", vm_id);
            report.quarantined += 1;
            return false;
        };

        // Detach every occupied vCPU slot.  `free_vcpu` also clears the
        // table entry on success, so the copied `vcpu_ids` is used only as
        // the list. Child vCPUs are logged at rank 2 (the Vm's teardown
        // rank). REV-06: children upgrade through `live_handle` — a stale
        // table entry never lets the free touch a recycled occupant.
        let mut all_detached = true;
        for &opt in vcpu_ids.iter().flatten() {
            let ok = match self.live_handle(CapType::Vcpu, opt) {
                Some(child) => self.free_vcpu(child, report, 2),
                None => {
                    crate::serial_println!("[TEARDOWN] vCPU {} not found in registry", opt);
                    report.quarantined += 1;
                    true
                }
            };
            if !ok {
                all_detached = false;
            }
        }

        // §9.5: copy the Vm's accumulated run-CPU history to the GuestMemory
        // so the rank-3 gmem flush can issue it even after the Vm is gone.
        if let Some(gmem) = self.gmem_object_mut(gmem_id) {
            let _ = gmem
                .flush_cpu_mask
                .fetch_or(run_cpu_mask, core::sync::atomic::Ordering::Release);
        }

        if !all_detached {
            crate::serial_println!(
                "[TEARDOWN] Vm {} quarantined: a vCPU entry survived detach",
                vm_id
            );
            report.quarantined += 1;
            return false;
        }

        self.vms[(vm_id - 1) as usize].object = None;
        report.vms_freed += 1;
        let _ = report.events.push((CapType::Vm, vm_id, 2));
        true
    }

    /// §9.5: free one `GuestMemory` object.  Issues the guest-TLB flush
    /// (or the recorded broadcast simplification) using the accumulated
    /// run-CPU history, then drops the object.  On flush failure the
    /// object stays in the registry — a retired root with unflushed
    /// translations must not be freed into reuse (§9.5/§9.6).
    /// REV-06: generation-authoritative — a stale handle is a no-op.
    fn free_gmem(&mut self, handle: ObjectHandle, report: &mut DestroyCspaceReport) -> bool {
        if !self.slot_matches_handle(CapType::GuestMemory, handle) {
            return false;
        }
        let gmem_id = handle.id;
        let run_cpu_mask = if let Some(gmem) = self.gmem_object(gmem_id) {
            gmem.flush_cpu_mask
                .load(core::sync::atomic::Ordering::Acquire)
        } else {
            crate::serial_println!("[TEARDOWN] GuestMemory {} not found in registry", gmem_id);
            report.quarantined += 1;
            return false;
        };

        if let Some(gmem) = self.gmem_object_mut(gmem_id) {
            match gmem.teardown() {
                Err(reason) => {
                    crate::serial_println!(
                        "[TEARDOWN] GuestMemory {} quarantined: {}",
                        gmem_id,
                        reason
                    );
                    report.quarantined += 1;
                    return false;
                }
                Ok(()) => {
                    // Log the flush set as a simplification record.
                    crate::serial_println!(
                        "[TEARDOWN] GuestMemory {} flush set mask={:#x}",
                        gmem_id,
                        run_cpu_mask
                    );
                    // §9.5 ordering pin: teardown() commits
                    // `flush_committed` only after the root's
                    // invalidation executed on the whole mask — the
                    // drop below frees EPT/NPT table pages into a PMM
                    // that can no longer hand out a still-translated
                    // frame.  A committed-false result would be a
                    // contract breach; quarantine rather than free.
                    if !gmem
                        .flush_committed
                        .load(core::sync::atomic::Ordering::Acquire)
                    {
                        crate::serial_println!(
                            "[TEARDOWN] GuestMemory {} quarantined: flush not committed",
                            gmem_id
                        );
                        report.quarantined += 1;
                        return false;
                    }
                }
            }
        }

        self.gmems[(gmem_id - 1) as usize].object = None;
        report.gmems_freed += 1;
        let _ = report.events.push((CapType::GuestMemory, gmem_id, 4));
        true
    }

    /// R0.6 §3.3/§9.6: free one `DmaDomain` object.  Unmaps every recorded
    /// IOVA mapping (releasing the frame DMA reference count), then drops
    /// the object.  The preflight already ensures the domain is `Quiesced` or
    /// `Quarantined` with `containment_confirmed`; if that somehow changed,
    /// the object is quarantined rather than freed.
    /// REV-06: generation-authoritative — a stale handle is a no-op.
    fn free_dma_domain(
        &mut self,
        handle: ObjectHandle,
        report: &mut DestroyCspaceReport,
    ) -> bool {
        if !self.slot_matches_handle(CapType::DmaDomain, handle) {
            return false;
        }
        let domain_id = handle.id;
        let Some(domain) = self.dma_domain_object(domain_id) else {
            crate::serial_println!("[TEARDOWN] DmaDomain {} not found in registry", domain_id);
            report.quarantined += 1;
            return true;
        };

        match domain.lifecycle {
            crate::dma_domain::DmaDomainLifecycle::Quiesced => {}
            crate::dma_domain::DmaDomainLifecycle::Quarantined if domain.containment_confirmed => {}
            _ => {
                crate::serial_println!(
                    "[TEARDOWN] DmaDomain {} quarantined: not teardown-eligible",
                    domain_id
                );
                if let Some(domain) = self.dma_domain_object_mut(domain_id) {
                    domain.lifecycle = crate::dma_domain::DmaDomainLifecycle::Quarantined;
                    // SEC-16-C: a FORCED quarantine carries no containment
                    // proof — never let a stale attestation ride the
                    // demotion into the teardown-eligible class.
                    domain.containment_confirmed = false;
                }
                report.quarantined += 1;
                return false;
            }
        }

        // Move mappings out and release each backing frame's DMA ref count.
        let mut mappings: heapless::Vec<
            crate::dma_domain::DmaMapping,
            { crate::dma_domain::MAX_DMA_DOMAIN_MAPPINGS },
        > = heapless::Vec::new();
        {
            let Some(domain) = self.dma_domain_object_mut(domain_id) else {
                report.quarantined += 1;
                return false;
            };
            core::mem::swap(&mut domain.mappings, &mut mappings);
        }
        for mapping in mappings.iter() {
            if let Some(frame) = self.frame_object_mut(mapping.frame_ref) {
                frame.dma_ref_count = frame.dma_ref_count.saturating_sub(1);
            }
        }

        // §3.3 step 2/3/4: IOTLB flush, device-table removal, page-table
        // root free are behind the `iommu-program` gate.  With the pure-
        // software implementation, the object record is the authoritative
        // teardown record, so the object can be dropped.
        #[cfg(test)]
        if TEST_FREE_HELPER_FAIL.swap(false, Ordering::AcqRel) {
            // 19.13 REV-09 seam: a backend refusal at the last step of a
            // Phase-B free — the caller must count it retained.
            return false;
        }
        // R-16-F: retire the broker's (device, domain, generation)
        // attachment claims bound to this domain instance BEFORE the
        // object record drops — the domain token `clear_dma_attachment`
        // needs dies with the record, and no other reachable path
        // releases the claim, so a leaked `attachment_issued` would
        // brick the device for re-issue forever. Domain-token scoped:
        // claims on other domains are untouched. `PHASE2_BROKER` exists
        // only where `platform::wiring` does (`r02b-i1-logical-topology`,
        // or always on the host mirror); a broker-less build can hold
        // no claims.
        #[cfg(any(test, feature = "r02b-i1-logical-topology"))]
        if let Some(domain) = self.dma_domain_object(domain_id) {
            if let Some(broker) = PHASE2_BROKER.lock().as_mut() {
                let _ = broker.clear_dma_attachments_for_domain(domain.broker_token());
            }
        }
        self.dma_domains[(domain_id - 1) as usize].object = None;
        // REV-07: the slot's queue entry dies with the object — no stale
        // generation may linger to be drained later.
        purge_pending_reclaim(domain_id);
        report.dma_domains_freed += 1;
        let _ = report.events.push((CapType::DmaDomain, domain_id, 3));
        true
    }

    /// R0.6 §3.2 destroy preflight: a `DmaDomain` object that will be freed
    /// by this `destroy_cspace` (no valid cap outside the destroyed tree)
    /// must be `Quiesced`, or `Quarantined` with `containment_confirmed`.
    /// Returns `Err` with **zero mutation** if any domain is not teardown-
    /// eligible (R-16-1 / A-16-5).
    /// REV-06: a stale candidate is skipped — it names a dead instance.
    fn dma_domain_teardown_preflight(
        &self,
        candidates: &heapless::Vec<(CapType, ObjectHandle), 256>,
        tree: &heapless::Vec<u64, 64>,
    ) -> Result<(), &'static str> {
        for &(cap_type, handle) in candidates.iter() {
            if cap_type != CapType::DmaDomain {
                continue;
            }
            if !self.slot_matches_handle(cap_type, handle) {
                continue;
            }
            let obj_id = handle.id;
            // If the domain is still referenced outside the tree being
            // destroyed, it survives this destroy and the tree owner is not
            // the last reference.
            if self.object_referenced_valid_outside_tree(cap_type, handle, tree) {
                continue;
            }
            let Some(domain) = self.dma_domain_object(obj_id) else {
                continue;
            };
            match domain.lifecycle {
                crate::dma_domain::DmaDomainLifecycle::Quiesced => continue,
                crate::dma_domain::DmaDomainLifecycle::Quarantined
                    if domain.containment_confirmed =>
                {
                    continue;
                }
                _ => {
                    return Err("DmaDomain not quiesced: quiesce before revocation");
                }
            }
        }
        Ok(())
    }

    /// True when any cnode outside `tree` still holds a valid capability of
    /// the given type referencing `handle`. REV-06: generation-exact — a
    /// stale handle cannot be referenced (a live cap names the current
    /// generation).
    fn object_referenced_valid_outside_tree(
        &self,
        cap_type: CapType,
        handle: ObjectHandle,
        tree: &heapless::Vec<u64, 64>,
    ) -> bool {
        if !self.slot_matches_handle(cap_type, handle) {
            return false;
        }
        let cdt = CDT.lock();
        for (idx, opt) in self.cnodes.iter().enumerate() {
            let cnode_id = (idx + 1) as u64;
            if tree.contains(&cnode_id) {
                continue;
            }
            let Some(cnode) = opt.object.as_ref() else {
                continue;
            };
            let slots = cnode.num_slots();
            for i in 0..slots {
                if let Some(cap) = cnode.get(i) {
                    if cap.cap_type == cap_type
                        && cap.object_ref == handle.id
                        && self.cap_names_live_object(&cap)
                        && Self::cap_edge_valid_with(&cap, &cdt)
                    {
                        return true;
                    }
                }
            }
        }
        false
    }
}

/// A2 bringup evidence (PLAN-PHASE7 7.2 exit gate): build a self-contained
/// minimal CSpace (root CNode + bootstrap untyped), retype one frame from
/// the untyped, destroy the CSpace, and assert registry-count conservation
/// (objects_in == objects_out) plus PMM conservation (the untyped's whole
/// range returns exactly once — the retyped frame inside it is never
/// double-freed).
#[cfg(feature = "bringup-self-tests")]
pub fn a2_cspace_destroy_self_test() {
    let counts_before = registry_counts();
    let pmm_before = crate::mm::pmm::PMM.lock().free_frames();

    let Ok(root_cap) = create_minimal_root_cspace() else {
        crate::serial_println!("[A2] cspace destroy: FAIL reason=create");
        return;
    };
    let root_id = root_cap.object_ref;

    // The bootstrap untyped lives at ROOT_UNTYPED_SLOT; retype one 4K
    // frame from it into slot 2. The retained `Capability` (not a bare
    // id) is what G-3 revalidates inside the use-side hold.
    let Some(ut_cap) = ({
        let space = CAP_SPACE.lock();
        space
            .cnode(root_id)
            .and_then(|c| c.get(ROOT_UNTYPED_SLOT))
    }) else {
        crate::serial_println!("[A2] cspace destroy: FAIL reason=no-untyped");
        return;
    };
    if retype_into_slot(&root_cap, &ut_cap, 2, CapType::Frame, 12, 1).is_err() {
        crate::serial_println!("[A2] cspace destroy: FAIL reason=retype");
        return;
    }

    let counts_mid = registry_counts();
    let Ok(report) = destroy_cspace(&root_cap) else {
        crate::serial_println!("[A2] cspace destroy: FAIL reason=destroy");
        return;
    };
    let counts_after = registry_counts();
    let pmm_after = crate::mm::pmm::PMM.lock().free_frames();

    if counts_after == counts_before
        && counts_mid.cnodes == counts_before.cnodes + 1
        && counts_mid.untypeds == counts_before.untypeds + 1
        && counts_mid.frames == counts_before.frames + 1
        && report.cnodes == 1
        && report.untypeds == 1
        && report.frames == 1
        && pmm_after == pmm_before
    {
        crate::serial_println!(
            "[A2] cspace destroy: PASS cnodes=1 untypeds=1 frames=1 phys_freed={} pmm_before={} pmm_after={}",
            report.phys_bytes_freed,
            pmm_before,
            pmm_after
        );
    } else {
        crate::serial_println!(
            "[A2] cspace destroy: FAIL before={:?} mid={:?} after={:?} report={:?} pmm {}->{}",
            counts_before,
            counts_mid,
            counts_after,
            report,
            pmm_before,
            pmm_after
        );
    }
}
