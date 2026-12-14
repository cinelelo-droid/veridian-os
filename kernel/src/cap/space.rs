//! # Capability Space Manager
//!
//! Owns CNodes and capability-addressable kernel objects used by syscalls.
//!
//! Uses static pre-allocated arrays to achieve zero-dynamic-allocation.

use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

// orch4-smprace: CAP_SPACE is held across the map/unmap doors' TLB
// shootdown ack wait; a contended acquirer (IF=0 in every syscall)
// services the pending request instead of starving the initiator.
use crate::mm::tlb::ShootdownServicingMutex as Mutex;

use crate::ipc::endpoint::IpcEndpoint;
use crate::ipc::notification::{Notification, SignalConsume};
use crate::mm::address::PhysAddr;

// SEC02-NARROW-1: `reserved_window` duplicates the page size numerically so
// the framebuffer derivation stays `crate::`-free and host-compilable. Pin it
// against the real constant here, where both are in scope, so a change to
// either one is a compile error rather than a silent unaligned window.
const _: () = assert!(
    reserved_window::FRAMEBUFFER_PAGE_SIZE == crate::mm::address::PAGE_SIZE
);

use super::capability::{
    created_cap_rights, CapRights, CapType, Capability, InterruptAuthored, ObjectHandle, TableId,
    CDT_NODE_NONE, GEN_NONE,
};
use super::cdt::{CapDerivationTree, CDT, MAX_CDT_NODES};
use super::cnode::CNode;
use super::transfer_policy::destination_cnode_allows_insert;
use super::untyped::{UntypedMemory, UntypedProvenance};
use crate::dma_domain::{DmaDomainError, DmaDomainObject, MAX_DMA_DOMAINS};
#[cfg(feature = "iommu-program")]
use crate::pci::device::Bdf;
#[cfg(any(
    test,
    all(
        feature = "iommu-program",
        feature = "virtio",
        feature = "r02b-i1-logical-topology"
    )
))]
use crate::platform::broker::authority::DeviceAttachmentId;
#[cfg(any(
    test,
    all(
        feature = "iommu-program",
        feature = "virtio",
        feature = "r02b-i1-logical-topology"
    )
))]
use crate::platform::broker::error::BrokerError;
#[cfg(any(
    test,
    all(
        feature = "iommu-program",
        feature = "virtio",
        feature = "r02b-i1-logical-topology"
    )
))]
use crate::platform::broker::policy::{
    IommuAcsEvidence, IommuAssignmentInput, IommuAssignmentResult, IommuUnsafeCapabilities,
};
use crate::platform::device_tree::{
    msi_evidence_covers, AuthorityGrantClass, DeviceId, DeviceTree, MmioWindow,
    AUTHORITY_RECORD_NAMESPACE, DECLARED_DEVICE_NAMESPACE, MAX_IRQ_SOURCES, MAX_MMIO_WINDOWS,
};
use crate::platform::interrupt::{
    AuthoredIrqConfig, InterruptSource, IrqPolarity, IrqTrigger, PciBdf,
};
use crate::platform::iommu_wiring::{dma_scope_installable, resolve_protection, DeviceProtection};
use crate::platform::ownership::{self, pack_owner_root, ClaimRecordState};
// SEC-02: the single definition of the declared reserved/MMIO window.
use crate::platform::reserved_window::{self, CarveDecision, NothingReason};
#[cfg(any(
    test,
    all(
        feature = "iommu-program",
        feature = "virtio",
        feature = "r02b-i1-logical-topology"
    )
))]
use crate::platform::wiring::PHASE2_BROKER;
#[cfg(any(
    test,
    all(
        feature = "iommu-program",
        feature = "virtio",
        feature = "r02b-i1-logical-topology"
    )
))]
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

/// R-19-2 (§2.3) parent reference -- the untyped instance this object was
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
// with `init` -- single source of truth in veridian-shared::slot_layout.
const ROOT_SELF_SLOT: usize = veridian_shared::slot_layout::BOOTSTRAP_ROOT_SELF_SLOT as usize;
const ROOT_UNTYPED_SLOT: usize = veridian_shared::slot_layout::BOOTSTRAP_ROOT_UNTYPED_SLOT as usize;
const ROOT_IOPORT_SLOT: usize = veridian_shared::slot_layout::BOOTSTRAP_ROOT_IOPORT_SLOT as usize;
const ROOT_INTERRUPT_SLOT: usize =
    veridian_shared::slot_layout::BOOTSTRAP_ROOT_INTERRUPT_SLOT as usize;
const ROOT_FRAME_UNTYPED_SLOT: usize =
    veridian_shared::slot_layout::BOOTSTRAP_ROOT_FRAME_UNTYPED_SLOT as usize;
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
// F-MM-1-7: crate-visible so the syscall doors that size mapping
// scratch arrays derive from it instead of re-typing the literal.
pub(crate) const MAX_MAPPINGS: usize = 4;
/// F-24.8a-1 + F-UR-7: a retype IoMem window spans one leaf granule
/// (`size_bits` in {12,21,30}, `count=1` -- validator at
/// `validate_retype_request`), so a 2 MiB / 1 GiB window can
/// legitimately cover several declared devices. The bound keeps the
/// covered-device bind loop bounded; overflow fails closed.
const MAX_RETYPE_COVERED_DEVICES: usize = 8;
// F-UR-REV-4 (corr-w25-untyped-rev): the largest single memset burst
// the F-UR-1 scrub issues under the CAP_SPACE hold -- one 2 MiB huge
// page per `write_bytes`, so a maximal 1 GiB carve chunks into 512
// bounded writes instead of one unbounded memset.
const FRAME_SCRUB_CHUNK_BYTES: u64 = 2 * 1024 * 1024;

/// F-UR-6 (w25-fix-untyped-retype): physical windows the kernel
/// programs through the direct map -- the slot-20 foreign untyped must
/// never cover them or INV-DD-12 minting would hand live IoMem caps
/// over kernel-local registers to the SystemManager root. Bases:
/// mm/mod.rs IOAPIC identity map and mm/tlb.rs `LAPIC_BASE`.
/// F-UR-REV-1 (corr-w25-untyped-rev): the const set covers only the
/// two static bases -- the kernel also programs MMIO windows at
/// firmware-reported dynamic bases this table cannot name: every VT-d
/// DMAR DRHD unit's `register_base` (iommu/intel_vtd.rs `VtdRegs::map`),
/// the HPET `physical_address` window (acpi/hpet.rs), each MCFG
/// ECAM span (pci/ecam.rs `map_ecam_page`), and -- F-CUR-REV-2
/// (corr-w25-cur-rev) -- every AMD-Vi IVRS IVHD unit's `iommu_base`
/// register page (iommu/amd_vi.rs `AmdRegs::map`) plus each IVMD
/// device-range window (acpi/ivrs.rs). Those live in
/// `KERNEL_PROGRAMMED_MMIO`, populated by
/// `register_kernel_mmio_from_acpi` from the same parsed tables the
/// phys-deny / inventory join consumes.
const KERNEL_OWNED_MMIO: &[(u64, u64)] = &[
    (0xFEC0_0000, 0x1000), // IOAPIC -- mm/mod.rs identity map
    (0xFEE0_0000, 0x1000), // LAPIC -- mm/tlb.rs LAPIC_BASE
];

/// F-UR-REV-1 (corr-w25-untyped-rev): bound for the dynamic guard set
/// -- MAX_DMAR_DRHDS (8) register pages + MAX_MCFG_ENTRIES (8) ECAM
/// spans + the HPET window can never reach it, so a denied push is
/// impossible by construction. F-CUR-REV-2 (corr-w25-cur-rev): the
/// bound grew for the IVRS arm -- + MAX_IVHD_BLOCKS (8) IVHD register
/// pages + MAX_IVMD_BLOCKS (8) device-range windows raises the proven
/// worst case to 33, still unreachable here.
const MAX_KERNEL_PROGRAMMED_MMIO: usize = 48;

/// F-UR-REV-1 (corr-w25-untyped-rev): kernel-programmed MMIO windows
/// at dynamic, firmware-reported bases -- the second half of the
/// slot-20 guard set. Populated once at the ACPI probe from the same
/// parsed tables `boot_resource_hints` feeds the phys-deny /
/// inventory join: each DMAR DRHD `register_base` page, the HPET
/// `physical_address` window, every MCFG ECAM span, each AMD-Vi IVHD
/// `iommu_base` page, and every IVMD device-range window.
static KERNEL_PROGRAMMED_MMIO: Mutex<heapless::Vec<(u64, u64), MAX_KERNEL_PROGRAMMED_MMIO>> =
    Mutex::new(heapless::Vec::new());

/// F-UR-REV-1 (corr-w25-untyped-rev): true when `candidate` overlaps a
/// registered kernel-programmed MMIO window -- a DMAR DRHD
/// `register_base` page, the HPET `physical_address` window, an
/// MCFG ECAM span, an AMD-Vi IVHD `iommu_base` page, or an IVMD
/// device-range window.
fn kernel_programmed_mmio_overlaps(candidate: MmioWindow) -> bool {
    KERNEL_PROGRAMMED_MMIO.lock().iter().any(|&(base, len)| {
        MmioWindow::new(base, len).map_or(false, |kwin| kwin.overlaps(candidate))
    })
}

/// F-UR-REV-1 (corr-w25-untyped-rev): populate the dynamic guard set
/// from the parsed ACPI tables -- the same sources
/// `boot_resource_hints` feeds the phys-deny / inventory join. Every
/// VT-d DMAR DRHD unit's `register_base` page, the HPET
/// `physical_address` window, each MCFG ECAM span, every AMD-Vi IVHD
/// unit's `iommu_base` page, and each IVMD device-range window joins
/// the registry the slot-20 scan consults. Dedup keeps a replayed probe
/// idempotent; the registry bound provably covers the sources, so a
/// dropped push cannot under-guard. `acpi`-gated like its only caller
/// -- a build without ACPI has no DMAR/HPET/MCFG to program, so the
/// dynamic set stays honestly empty there.
#[cfg(feature = "acpi")]
pub fn register_kernel_mmio_from_acpi(tables: &crate::acpi::AcpiTables) {
    let mut windows = KERNEL_PROGRAMMED_MMIO.lock();
    let mut push = |base: u64, len: u64| {
        if len != 0 && !windows.iter().any(|&w| w == (base, len)) {
            let _ = windows.push((base, len));
        }
    };
    // The DMAR parser compiles only under iommu / logical-topology --
    // exactly the builds where the kernel programs DRHD registers, so
    // the leg is gated identically.
    #[cfg(any(feature = "iommu", feature = "r02b-i1-logical-topology"))]
    if let Some(desc) = tables.dmar {
        if let Ok(dmar) = crate::acpi::dmar::parse(desc) {
            for drhd in dmar.drhds.iter() {
                // One 4 KiB register page per DRHD unit -- the
                // alignment `VtdRegs::map` requires.
                push(drhd.register_base, 0x1000);
            }
        }
    }
    // F-CUR-REV-2 (corr-w25-cur-rev): the IVRS parser compiles only
    // under iommu -- exactly the builds where the kernel programs
    // AMD-Vi IVHD registers (`AmdRegs::map`), so the leg is gated
    // identically. IVMD windows are already validated page-aligned,
    // nonzero, and non-wrapping by `parse_ivmd` (F-ACPI-6).
    #[cfg(feature = "iommu")]
    if let Some(desc) = tables.ivrs {
        if let Ok(ivrs) = crate::acpi::ivrs::parse(desc) {
            for ivhd in ivrs.ivhds.iter() {
                // One 4 KiB register page per IVHD unit -- the
                // alignment `AmdRegs::map` requires.
                push(ivhd.iommu_base, 0x1000);
            }
            for ivmd in ivrs.ivmds.iter() {
                push(ivmd.memory_base, ivmd.memory_length);
            }
        }
    }
    if let Some(hpet) = tables.hpet {
        let start = hpet.mapping_page_start();
        if let Ok(end) = hpet.mapping_page_end_exclusive() {
            push(start, end.saturating_sub(start));
        }
    }
    if let Some(mcfg) = &tables.mcfg {
        for entry in mcfg.entries.iter() {
            // 1 MiB of ECAM config space per bus number -- the same
            // extent `boot_resource_hints` pushes onto phys_deny.
            let span = u64::from(entry.end_bus) - u64::from(entry.start_bus) + 1;
            if let Some(end) = entry.base_address.checked_add(span << 20) {
                let base = entry.base_address & !0xFFF;
                let end_up = end.checked_add(0xFFF).map_or(end, |e| e & !0xFFF);
                push(base, end_up.saturating_sub(base));
            }
        }
    }
}

/// Bootstrap distribution profile for a new process root CSpace (ADR-0005).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

/// R0.8 §2.4 (Phase 24.3): one root CNode's creation-time profile,
/// keyed by the generation-exact registry handle -- a recycled root
/// slot never inherits the dead root's profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RootProfileRecord {
    root_id: u64,
    root_gen: u32,
    profile: RootCspaceProfile,
}

const MAX_REGISTRY_CNODES: usize = 256;
const MAX_REGISTRY_UNTYPEDS: usize = 256;
const MAX_REGISTRY_ENDPOINTS: usize = 256;
const MAX_REGISTRY_NOTIFICATIONS: usize = 256;
/// a-i1-corr (A-I1-1): pub(crate) -- `delete_thread` sizes its
/// captured-binding buffer by the same bound: a thread can never carry
/// more bound TCB objects than the registry itself holds.
pub(crate) const MAX_REGISTRY_TCBS: usize = 256;
const MAX_REGISTRY_FRAMES: usize = 12288;
// R0.5 (Phase 14 / A1): Vm-family object registries -- capacities live in
// crate::vm so the object model and the registry share one bound.
const MAX_REGISTRY_VMS: usize = vm::MAX_VMS;
const MAX_REGISTRY_VCPUS: usize = vm::MAX_VCPUS;
const MAX_REGISTRY_GMEMS: usize = vm::MAX_GMEMS;
// R0.6 (Phase 18 / A1): DmaDomain object registry.
const MAX_REGISTRY_DMA_DOMAINS: usize = MAX_DMA_DOMAINS;
// A-D1-1: SharedFrame window objects -- one delegated GPA window per
// outstanding delegation; the bound is the gmem table's multiple.
const MAX_REGISTRY_SHARED_FRAMES: usize = 64;

/// A-D1-1: the largest SharedFrame window, in 4 KiB pages. Derive
/// refuses a wider span so the coverage scan and the unmap sweep
/// stay bounded. A-D1-5 lifted the bound 1024 → 524288 (2 GiB): a
/// `SHAREDFRAME_MAP_1G` install's whole 262144-page extent must fit
/// inside the delegated window -- two leaves' worth keeps the
/// A-D1-2 window authority, not just a single leaf.
pub(crate) const SHAREDFRAME_MAX_PAGES: u32 = 524288;

/// A-D1-1: installed-mapping records a SharedFrame object tracks -- one
/// per `SYS_SHAREDFRAME_MAP` commit; bounded like `MAX_MAPPINGS` but
/// scaled to the delegated window.
const MAX_SHARED_INSTALLS: usize = 64;
/// A-D1-8: space-level narrowed-bound ledger capacity -- covers four
/// windows' worth of fully-bound pages before the honest
/// capacity-reached refusal lands.
const MAX_SHARED_NARROWED_BOUNDS: usize = MAX_REGISTRY_SHARED_FRAMES * 4;

/// A-D1-11: a window's DMA-program proof records the whole bound
/// device-set -- every device carrying the bound DID's live assignment.
/// Every member of a claim domain's assignment arrives through a
/// `VirtioDevice` cap, so the VirtIO handoff table's bound
/// (`virtio::handoff::MAX_VIRTIO_DEVICES`) caps any set the door can
/// mint; the literal keeps `SharedFrameObject` buildable in profiles
/// without the virtio surface, and the compile-time tie below refuses
/// a table widening that would silently narrow the door's record.
const MAX_DMA_PROGRAMMED_DEVICES: usize = 4;
#[cfg(any(feature = "virtio", test))]
const _: () = assert!(crate::virtio::handoff::MAX_VIRTIO_DEVICES <= MAX_DMA_PROGRAMMED_DEVICES);

/// F-30-06-1 / 31.8: `destroy_cspace` Phase-2 candidate-table bound.
/// Sized past the whole registry population (256+256+256+256+256+12288
/// +16+64+16+16 = 13680 live objects -- dedup means candidates are at
/// most the live objects plus stale-generation duplicates), so a real
/// bulk-window teardown -- ~1 Ki live frame caps now, ~32 K caps at the
/// K target over the same <=12288-object frame registry -- cannot trip
/// it. A pathological tree of stale-generation or non-registry caps
/// can still exceed the bound; the push stays fail-closed
/// (`cspace object overflow`) rather than truncating -- a truncated
/// preflight would silently skip candidates the fail-closed gates
/// must see.
const MAX_DESTROY_CANDIDATES: usize = 16384;

/// F-30-06-1 / 31.8: the `destroy_cspace` candidate workspace -- shared
/// static because the sized table is far too large for a kernel stack.
/// Every destroy entry runs under `CAP_SPACE`, so at most one pass
/// uses it at a time; the lock is strictly leafward
/// (`CAP_SPACE` → `DESTROY_CANDIDATES` → {CDT, vCPU, PENDING_RECLAIM}),
/// never the reverse.
static DESTROY_CANDIDATES: Mutex<
    heapless::Vec<(CapType, ObjectHandle), MAX_DESTROY_CANDIDATES>,
> = Mutex::new(heapless::Vec::new());

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FrameMapping {
    pub vspace_root: PhysAddr,
    /// F-MEM-REV-1-1: the vspace incarnation this record was minted
    /// against. Consults match on (root, generation) -- a record salted
    /// with an older generation can never resurrect as live bookkeeping
    /// on a re-issued phys.
    pub vspace_generation: u64,
    pub user_vaddr: u64,
    pub map_flags: u64,
    pub mapper_cspace_root: ObjectHandle,
    /// F-20-4: the PTE was cleared but the acknowledged shootdown timed
    /// out. The record is shootdown-pending -- the reclaim pass must
    /// RE-DRIVE the shootdown for (vspace_root, user_vaddr) instead of
    /// resolving `translate → None` and dropping it as stale bookkeeping
    /// (the PTE is already gone, so translate can never prove the stale
    /// remote TLB entry is gone).
    pub shootdown_pending: bool,
}

#[derive(Clone)]
pub struct FrameObject {
    phys_base: PhysAddr,
    size_bits: u8,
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

    /// F-20-5: `true` when a mapping slot is free. Map call sites must
    /// check this BEFORE committing the PTE -- a PTE without a record is
    /// a frame the reclaim pass cannot see.
    pub(crate) fn has_mapping_capacity(&self) -> bool {
        self.mappings.iter().any(|slot| slot.is_none())
    }

    /// F-20-5: now fallible -- returns `Err` when `MAX_MAPPINGS` records
    /// already exist. Callers must pre-check `has_mapping_capacity`
    /// before `map_page` (or roll back the committed PTE on `Err`).
    pub(crate) fn add_mapping(
        &mut self,
        vspace_root: PhysAddr,
        user_vaddr: u64,
        map_flags: u64,
        mapper_cspace_root: ObjectHandle,
    ) -> Result<(), &'static str> {
        let mapping = FrameMapping {
            vspace_root,
            // CREATED_VSPACES is a leaf -- safe under the CAP_SPACE hold
            // every caller already carries.
            vspace_generation: crate::mm::vmm::vspace_generation_of(vspace_root),
            user_vaddr,
            map_flags,
            mapper_cspace_root,
            shootdown_pending: false,
        };
        for slot in self.mappings.iter_mut() {
            if slot.is_none() {
                *slot = Some(mapping);
                return Ok(());
            }
        }
        Err("frame mapping record capacity reached")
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

    /// F-20-4: mark the record for (vspace_root, user_vaddr)
    /// shootdown-pending. The canonical caller is an unmap that cleared
    /// the PTE but saw the acknowledged shootdown time out -- the record
    /// must not be dropped by the next pass's `translate → None` arm.
    /// `SYS_SHAREDFRAME_PROTECT` also marks the record when its in-place
    /// re-flag commits but the Protect shootdown is unproven -- pending
    /// there means "invalidation owed on a LIVE leaf", and consumers
    /// discriminate the leaf's state before applying the drop contract.
    pub(crate) fn mark_mapping_pending(&mut self, vspace_root: PhysAddr, user_vaddr: u64) {
        for slot in self.mappings.iter_mut() {
            if let Some(m) = slot {
                if m.vspace_root == vspace_root && m.user_vaddr == user_vaddr {
                    m.shootdown_pending = true;
                }
            }
        }
    }

    /// The live-leaf counterpart of `mark_mapping_pending`: after the
    /// re-driven acknowledged shootdown proves the invalidation landed,
    /// a still-present leaf's record is live bookkeeping again -- the
    /// owed-invalidation bit clears and the record is kept (the
    /// PTE-cleared leg resolves through the record-drop path instead).
    pub(crate) fn clear_mapping_pending(&mut self, vspace_root: PhysAddr, user_vaddr: u64) {
        for slot in self.mappings.iter_mut() {
            if let Some(m) = slot {
                if m.vspace_root == vspace_root && m.user_vaddr == user_vaddr {
                    m.shootdown_pending = false;
                }
            }
        }
    }
}

/// A-D1-3: the domain-side record a bound window's install planted --
/// the `DmaDomain` it was committed under (generation-exact identity --
/// a recycled domain slot can never be torn down as our record) plus
/// the exact `DmaMapping` tuple, so the unmap/destroy cascades release
/// precisely the row this install put down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SharedDmaInstall {
    pub domain: ObjectHandle,
    pub mapping: crate::dma_domain::DmaMapping,
}

/// A-D1-1: one installed user-space translation a `SharedFrame` window
/// carries -- the paired bookkeeping record to the backing `FrameObject`'s
/// own `FrameMapping` entry. Both sides are written inside the same
/// `SYS_SHAREDFRAME_MAP` commit and both are consulted on teardown: the
/// frame record lets `unmap_frame_translations` sweep the PTE when the
/// *frame* dies; this record lets `free_sharedframe` / `SYS_SHAREDFRAME_UNMAP`
/// sweep it when the *window* dies or is rolled back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SharedInstall {
    /// The `FrameObject` backing page this install was resolved through
    /// (generation-exact registry identity -- a recycled slot can never
    /// be torn down as our record).
    pub frame: ObjectHandle,
    /// The first window page this install covers -- `SYS_SHAREDFRAME_MAP`
    /// records the resolved gpa so `SYS_SHAREDFRAME_PROTECT` selects
    /// the installs covering one page regardless of later gmem
    /// remaps (A-D1-4). For a leaf install this is the leaf's base
    /// page; `leaf_pages` carries the leaf's span (W5 leaf-granular
    /// protect).
    pub gpa: u64,
    pub vspace_root: PhysAddr,
    /// The vspace incarnation this record was minted against -- same
    /// consult key as `FrameMapping::vspace_generation`.
    pub vspace_generation: u64,
    pub user_vaddr: u64,
    pub map_flags: u64,
    /// The CSpace root that ran `SYS_SHAREDFRAME_MAP` -- the unmap door's
    /// non-owner sweep keys on it.
    pub mapper_cspace_root: ObjectHandle,
    /// A-D1-3: the domain-side record this install planted when the
    /// window carried a binding -- `None` on unbound windows.
    pub dma: Option<SharedDmaInstall>,
    /// A-D1-7: `true` when the install resolved through a UC interval
    /// (a claim-minted IoMem leaf) -- the committed PTE carries the
    /// UC/WC memory type, and `SYS_SHAREDFRAME_PROTECT` re-derives it
    /// from this mark plus the demoted rights word instead of
    /// silently re-arming the leaf write-back.
    pub uc: bool,
    /// Pages the committed leaf covers -- 1 for a 4 KiB install, 512
    /// for `SHAREDFRAME_MAP_HUGE`, 262144 for `SHAREDFRAME_MAP_1G`
    /// (W5 leaf-granular protect). Recorded at map: `map_flags` is
    /// rewritten by `SYS_SHAREDFRAME_PROTECT` and the backing frame
    /// may be dead at consult time, so leaf coverage is install
    /// bookkeeping, never a frame lookup.
    pub leaf_pages: u32,
}

/// A-D1-8: one window extent's narrowed authority bound -- the demoted
/// `FRAME_MAP_*` ceiling `SYS_SHAREDFRAME_PROTECT` records against the
/// demoted leaf's whole extent. The ledger is the window's own
/// authority record, not the install's: entries outlive the installs
/// they demoted, so a leaf demoted then uninstalled still refuses a
/// wider re-install anywhere inside its extent, and a nested window's
/// effective bound is the chain minimum over its own bounds plus every
/// live ancestor's (a rights-narrowing propagates down the derive
/// chain without copying entries). Entries are keyed by the owner
/// window's generation-exact handle -- the record dies with the
/// window (`free_sharedframe` evicts them; a recycled slot's stale
/// records can never consult-match anyway).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SharedNarrowBound {
    /// The window the bound belongs to -- generation-exact handle.
    pub owner: ObjectHandle,
    /// First window page (absolute gpa) of the covered extent.
    pub gpa: u64,
    /// Pages the bound covers -- the demoted leaf's recorded span
    /// (`SharedInstall::leaf_pages`): 1 for a 4 KiB leaf, 512 or
    /// 262144 for a huge/1 GiB one. F-CAP2-1: the demote is
    /// leaf-scoped wholesale, so the persisted bound names the
    /// leaf's whole extent `[gpa, gpa + leaf_pages*4096)`, never
    /// just the page the protect call happened to name -- a
    /// sub-extent re-install inside the demoted leaf would
    /// otherwise escape the recorded bound.
    pub leaf_pages: u32,
    /// The `FRAME_MAP_*` word installs over the extent must never
    /// exceed.
    pub flags: u64,
}

/// A-D1-1 `SharedFrame` -- a GPA-scoped delegated window over one
/// `GuestMemory` (R0_14 D-1 / R0_8 §7.3 / ADR-0002). The window grants
/// its holder install/uninstall authority over `[gpa_base,
/// gpa_base + len_pages·4KiB)` of the bound gmem's current mappings --
/// and nothing outside it. Backing resolution is map-time only: the
/// object binds the gmem instance (id + generation) it was derived
/// against and re-resolves each mapped page's HPA against the gmem's
/// live interval table at `SYS_SHAREDFRAME_MAP` -- no HPA is pinned at
/// derive.
pub struct SharedFrameObject {
    /// Registry id of the bound `GuestMemoryObject`.
    gmem_id: u64,
    /// The gmem slot generation this window was minted against -- a
    /// recycled gmem can never satisfy map's liveness consult.
    gmem_generation: u32,
    /// First guest-physical address of the delegated span (4 KiB
    /// aligned, verified inside the bound gmem's committed coverage at
    /// derive).
    gpa_base: u64,
    /// Span length in 4 KiB pages.
    len_pages: u32,
    /// The CSpace root that derived the window -- the unmap door's
    /// owner-sweep authority and the IPC cross-root transfer key.
    owner_cspace_root: ObjectHandle,
    /// Installed user-space translations (`SYS_SHAREDFRAME_MAP` commits).
    installed: [Option<SharedInstall>; MAX_SHARED_INSTALLS],
    /// A-D1-3: the `DmaDomain` this window is bound into -- recorded by
    /// `SYS_SHAREDFRAME_DMA_BIND`, generation-checked at every consult
    /// (`slot_matches_handle`), and never cleared while the object
    /// lives (the same sticky discipline `bind_iommu_did` carries).
    /// `None` = installs commit no domain-side records.
    dma_binding: Option<ObjectHandle>,
    /// A-D1-10: the domain-visibility rights ceiling the bind stamped --
    /// the RDX `bind_perms` word over `DMA_PERM_READ | DMA_PERM_WRITE`.
    /// 0 = unrestricted (the pre-amendment default, `R | W`); a nonzero
    /// word narrows each planted domain row to
    /// `install_perms & dma_bind_perms`.
    dma_bind_perms: u8,
    /// A-D1-11 (widening A-D1-8): the DMA-programmed device-set's
    /// packed BDFs (`segment<<16 | bus<<8 | device<<3 | function`) --
    /// recorded by `SYS_SHAREDFRAME_DMA_PROGRAM` after it plants every
    /// live install's `iova = gpa -> hpa` on the bound domain's
    /// second-level page table and programs EVERY bound member's
    /// context-table slot under the domain. Empty = the F-IOMMU-1-3
    /// stamped-domain refusal stays armed and installs plant
    /// claim-ledger rows only; non-empty = the map commit also plants
    /// each install's hardware SLPT row through a still-assigned
    /// member of the set. Re-binding to a different domain clears it --
    /// the proof was made against the old domain's DID.
    dma_programmed_devices: [Option<u32>; MAX_DMA_PROGRAMMED_DEVICES],
    /// A-D1-8: the parent window this frame was derived under on the
    /// A-D1-6 nested leg -- the generation-exact registry handle, so a
    /// recycled ancestor slot can never masquerade as the live parent.
    /// `None` on a gmem-derived root. The chain is the transitive
    /// scope a parent-scoped narrowing consults.
    parent: Option<ObjectHandle>,
}

impl SharedFrameObject {
    pub(crate) fn new(
        gmem_id: u64,
        gmem_generation: u32,
        gpa_base: u64,
        len_pages: u32,
        owner_cspace_root: ObjectHandle,
        parent: Option<ObjectHandle>,
    ) -> Self {
        Self {
            gmem_id,
            gmem_generation,
            gpa_base,
            len_pages,
            owner_cspace_root,
            installed: [None; MAX_SHARED_INSTALLS],
            dma_binding: None,
            dma_bind_perms: 0,
            dma_programmed_devices: [None; MAX_DMA_PROGRAMMED_DEVICES],
            parent,
        }
    }

    pub(crate) fn gmem_handle(&self) -> ObjectHandle {
        ObjectHandle {
            id: self.gmem_id,
            generation: self.gmem_generation,
        }
    }

    pub(crate) fn gpa_base(&self) -> u64 {
        self.gpa_base
    }

    pub(crate) fn len_pages(&self) -> u32 {
        self.len_pages
    }

    /// One past the last gpa of the window (cannot overflow: derive
    /// bounds the span by `SHAREDFRAME_MAX_PAGES` under the guest-phys
    /// limit).
    pub(crate) fn gpa_end(&self) -> u64 {
        self.gpa_base + self.len_pages as u64 * 4096
    }

    pub(crate) fn owner_cspace_root(&self) -> ObjectHandle {
        self.owner_cspace_root
    }

    pub(crate) fn installed(&self) -> &[Option<SharedInstall>; MAX_SHARED_INSTALLS] {
        &self.installed
    }

    /// Same capacity discipline as `FrameObject::has_mapping_capacity`:
    /// checked BEFORE the PTE is committed -- a PTE without a record is a
    /// translation the reclaim machinery cannot see.
    pub(crate) fn has_install_capacity(&self) -> bool {
        self.installed.iter().any(|slot| slot.is_none())
    }

    pub(crate) fn add_install(&mut self, install: SharedInstall) -> Result<(), &'static str> {
        for slot in self.installed.iter_mut() {
            if slot.is_none() {
                *slot = Some(install);
                return Ok(());
            }
        }
        Err("shared-frame install record capacity reached")
    }

    pub(crate) fn remove_install_exact(&mut self, install: SharedInstall) -> bool {
        for slot in self.installed.iter_mut() {
            if let Some(m) = slot {
                if *m == install {
                    *slot = None;
                    return true;
                }
            }
        }
        false
    }

    /// A-D1-3: the domain this window was bound into. Liveness is a
    /// consult (`slot_matches_handle`), not part of the record -- a
    /// dead domain's side was swept by its own free.
    pub(crate) fn dma_binding(&self) -> Option<ObjectHandle> {
        self.dma_binding
    }

    /// A-D1-10: the stamped bind-perms word -- 0 reads as the
    /// unrestricted `DMA_PERM_READ | DMA_PERM_WRITE` default.
    pub(crate) fn dma_bind_perms(&self) -> u8 {
        self.dma_bind_perms
    }

    /// A-D1-3: stamp the domain binding -- the door writes it once.
    /// A-D1-10: `perms` is the domain-visibility ceiling stamped
    /// alongside (0 = unrestricted); a same-domain narrowing re-bind
    /// re-stamps both fields, so the word never survives the binding
    /// it was minted under.
    /// A-D1-8: a re-bind onto a DIFFERENT domain drops the recorded
    /// program proof -- the stamp's DID it was made against is gone.
    pub(crate) fn bind_dma_domain(&mut self, domain: ObjectHandle, perms: u8) {
        if self.dma_binding != Some(domain) {
            self.dma_programmed_devices = [None; MAX_DMA_PROGRAMMED_DEVICES];
        }
        self.dma_binding = Some(domain);
        self.dma_bind_perms = perms;
    }

    /// A-D1-10: exact-match rewrite of a record's `dma` half -- the
    /// install-side half of the protect-narrow lockstep (mirrors
    /// `update_install_flags`; `None` drops the record when the
    /// domain row was removed).
    pub(crate) fn update_install_dma(
        &mut self,
        install: SharedInstall,
        dma: Option<SharedDmaInstall>,
    ) -> bool {
        for slot in self.installed.iter_mut() {
            if let Some(m) = slot {
                if *m == install {
                    m.dma = dma;
                    return true;
                }
            }
        }
        false
    }

    /// A-D1-11: the bound device-set the bound domain's SLPTs were
    /// programmed through -- packed BDFs, assignment order. All `None`
    /// until `SYS_SHAREDFRAME_DMA_PROGRAM` runs against a DID-stamped
    /// bound domain.
    #[allow(dead_code)] // consumers are all(iommu-program, not(test))
    pub(crate) fn dma_programmed_devices(&self) -> [Option<u32>; MAX_DMA_PROGRAMMED_DEVICES] {
        self.dma_programmed_devices
    }

    /// A-D1-8/A-D1-11: the F-IOMMU-1-3 stamped-domain consult -- `true`
    /// once the door recorded at least one programmed member.
    pub(crate) fn has_dma_program(&self) -> bool {
        self.dma_programmed_devices.iter().any(|d| d.is_some())
    }

    /// A-D1-11: the first recorded member of the device-set -- the
    /// A-D1-8 accessor's honest projection (a single-member set reads
    /// identically). The set accessor above is authoritative.
    #[allow(dead_code)] // kept for the w6-era consult surface
    pub(crate) fn dma_programmed_device(&self) -> Option<u32> {
        self.dma_programmed_devices
            .iter()
            .flatten()
            .next()
            .copied()
    }

    /// A-D1-11: stamp the program proof -- the packed BDFs
    /// (`segment<<16 | bus<<8 | device<<3 | function`) of the whole
    /// bound device-set whose context-table slots the door programmed.
    /// The stamp lands only after every member's program succeeded.
    #[allow(dead_code)] // production callers are all(iommu-program, virtio, r02b-i1)
    pub(crate) fn mark_dma_programmed(&mut self, devices: &[u32]) {
        self.dma_programmed_devices = [None; MAX_DMA_PROGRAMMED_DEVICES];
        for (slot, device) in self
            .dma_programmed_devices
            .iter_mut()
            .zip(devices.iter())
        {
            *slot = Some(*device);
        }
    }

    /// A-D1-9: drop the program proof -- the unbind door clears the
    /// recorded device after draining the installs' SLPT twins, so
    /// `sharedframe_map`'s stamped-domain refusal re-arms.
    #[allow(dead_code)] // production callers are all(iommu-program, virtio, r02b-i1)
    pub(crate) fn clear_dma_programmed(&mut self) {
        self.dma_programmed_devices = [None; MAX_DMA_PROGRAMMED_DEVICES];
    }

    /// A-D1-4: exact-match rewrite of a record's rights word -- the
    /// window-side half of `update_shared_install_flags` (mirrors
    /// `FrameObject::update_mapping_flags`).
    pub(crate) fn update_install_flags(
        &mut self,
        install: SharedInstall,
        new_flags: u64,
    ) -> bool {
        for slot in self.installed.iter_mut() {
            if let Some(m) = slot {
                if *m == install {
                    m.map_flags = new_flags;
                    return true;
                }
            }
        }
        false
    }

    /// A-D1-8 (corr): re-key the recorded claim tuple after a
    /// committed demote -- the install's `dma.mapping.perms` narrows to
    /// match the domain ledger row `narrow_shared_dma_claim` just
    /// rewrote, so the window-side record and the claim row keep
    /// matching exactly (the drop sweep's `position(|m| *m ==
    /// dma.mapping)` key). Runs only from the protect path: the match
    /// keys on the post-demote record (`map_flags` already rewritten).
    pub(crate) fn update_install_dma_perms(
        &mut self,
        install: SharedInstall,
        new_flags: u64,
        new_perms: u8,
    ) {
        let updated = SharedInstall {
            map_flags: new_flags,
            ..install
        };
        for slot in self.installed.iter_mut() {
            if let Some(m) = slot {
                if *m == updated {
                    if let Some(dma) = m.dma.as_mut() {
                        dma.mapping.perms = new_perms;
                    }
                    return;
                }
            }
        }
    }

    /// A-D1-8: the parent window this frame was derived under (nested
    /// leg only); narrowing consults walk the chain from here.
    pub(crate) fn parent(&self) -> Option<ObjectHandle> {
        self.parent
    }
}

#[derive(Clone, Copy)]
pub(crate) struct TcbObject {
    _phys_base: PhysAddr,
    _size_bits: u8,
    priority: u8,
    /// a-wave4-corr (m-WAVE4-3): set only once `set_priority` has
    /// configured a real value. A bind through a bare scratch/probe
    /// TCB (retype default still installed) applies NOTHING to the
    /// bound thread -- the liveness probe stays read-only instead of
    /// writing 128 onto the probed owner.
    priority_configured: bool,
    /// a-tcb-corr (F-TCB-1-4): the binding records the incarnation
    /// (thread idx, slot generation), not the index alone -- a recycled
    /// index can never be mistaken for the bound thread at probe time.
    bound_thread: Option<(usize, u64)>,
    /// ADR-0013: the last (idx, generation) this object was unbound
    /// FROM -- a dead breadcrumb written by `unbind_thread`, cleared by
    /// `bind_thread`. Read-side only: `bound_thread()`/`bound_thread_idx()`
    /// mutators never see it, so the A-I1-1 stale-binding defense is
    /// untouched; `SYS_TCB_EXIT_STATUS` resolves it so a post-reap
    /// binding still authenticates the holder.
    dead_thread: Option<(usize, u64)>,
}

impl TcbObject {
    pub(crate) fn priority(&self) -> u8 {
        self.priority
    }

    pub(crate) fn set_priority(&mut self, priority: u8) {
        self.priority = priority;
        self.priority_configured = true;
    }

    /// The priority a bind should apply to the bound thread: `Some`
    /// only once `set_priority` configured one; `None` while the
    /// object still carries the retype default -- a bare scratch/probe
    /// bind is read-only on the probed thread (a-wave4-corr).
    pub(crate) fn configured_priority(&self) -> Option<u8> {
        self.priority_configured.then_some(self.priority)
    }

    pub(crate) fn bound_thread_idx(&self) -> Option<usize> {
        self.bound_thread.map(|(idx, _)| idx)
    }

    /// The bound thread's (idx, generation) pair -- the
    /// incarnation-exact probe every bound-door mutator revalidates.
    pub(crate) fn bound_thread(&self) -> Option<(usize, u64)> {
        self.bound_thread
    }

    pub(crate) fn bind_thread(&mut self, idx: usize, generation: u64) {
        self.bound_thread = Some((idx, generation));
        self.dead_thread = None;
    }

    pub(crate) fn unbind_thread(&mut self) {
        self.dead_thread = self.bound_thread.take();
    }

    /// ADR-0013: the dead breadcrumb -- the last (idx, generation) this
    /// object was unbound from. `None` while bound or never bound.
    pub(crate) fn dead_thread(&self) -> Option<(usize, u64)> {
        self.dead_thread
    }
}

/// Global capability-space/object registry.
pub static CAP_SPACE: Mutex<CapabilitySpace> = Mutex::new(CapabilitySpace::new());

/// NF-C1-1 (Phase 20.8): which phase of `ipc_deposit_and_commit`
/// refused, so callers can preserve the pre-existing requeue
/// semantics per failure class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DepositCommitError {
    /// The peer TCB slot is empty/out of range, the generation or state
    /// no longer matches, the timeout flag is set, or the peer has no
    /// CSpace root -- the peer must NOT be requeued.
    PeerGone(&'static str),
    /// The caller's in-hold `plan` refused before any deposit ran -- no
    /// destination slot was touched; the peer is still the live waiter
    /// the recheck validated.
    Rejected(&'static str),
    /// The internally-transactional deposit failed -- nothing was
    /// installed; the peer is still the live waiter we rechecked and
    /// may be requeued.
    Deposit(&'static str),
    /// IPC-FASE1 (decision A): the commit-time revalidation of the
    /// receiver's declared window failed -- the window changed between
    /// the pre-pop consult and this commit (userland rewrite or a
    /// dest-cnode mutation). Nothing was installed; the peer may be
    /// requeued; the sender-facing surface is `SYS_ERR_IPC_NO_RECV_SLOTS`.
    WindowRefused(&'static str),
}

impl DepositCommitError {
    pub fn message(self) -> &'static str {
        match self {
            Self::PeerGone(msg)
            | Self::Rejected(msg)
            | Self::Deposit(msg)
            | Self::WindowRefused(msg) => msg,
        }
    }
}

/// IPC-FASE1: where a cap deposit places its slots.
///   * `FreeScan` -- the legacy policy: free slots inside the
///     receiver's root CNode, scanned from slot 16 (unbuffered path).
///   * `Window` -- the explicit receive window: `dest_cnode_id`
///     (pre-resolved + revalidated inside the commit hold) and
///     `first_slot`; cap `i` lands at `first_slot + i`.
#[derive(Debug, Clone, Copy)]
pub(crate) enum IpcDepositSlotPlan {
    FreeScan,
    Window { dest_cnode_id: u64, first_slot: usize },
}

/// IPC-FASE1 (decision A): outcome of
/// `CapabilitySpace::ipc_endpoint_send_window_checked` -- the atomic
/// peek-consult-pop the SYS_SEND arm runs under one `CAP_SPACE` hold.
#[derive(Debug)]
pub(crate) enum IpcSendOutcome {
    /// `ep.send` delivered -- `peer` is the popped receiver the arm
    /// revalidates and commits against.
    Delivered {
        receiver_idx: usize,
        delivered_msg: crate::ipc::message::MessageRegisters,
        peer: Option<crate::ipc::endpoint::PoppedPeer>,
    },
    /// `ep.send` queued the sender -- unchanged legacy shape.
    Blocked,
    /// Rules 1/2/5: the head receiver's declared window refused the
    /// sender's caps -- the receiver stays queued, the sender learns
    /// `SYS_ERR_IPC_NO_RECV_SLOTS`.
    WindowRefused,
    /// IPC-FASE2 -- `ep.send_nb` found no deliverable receiver and
    /// queued nothing: the `SYS_NBSEND` arm maps this to
    /// `SYS_ERR_IPC_WOULD_BLOCK`.
    WouldBlock,
}

/// IPC-FASE1 (decision A): outcome of
/// `CapabilitySpace::ipc_endpoint_call_pop_checked` for SYS_CALL's
/// `pop_recv`.
#[derive(Debug)]
pub(crate) enum IpcCallPop {
    /// `pop_recv` delivered the head receiver.
    Popped(crate::ipc::endpoint::PoppedPeer),
    /// No deliverable receiver queued -- the client blocks.
    Empty,
    /// Rules 1/2/5 refused -- the client learns
    /// `SYS_ERR_IPC_NO_RECV_SLOTS` and never enters the reply wait.
    WindowRefused,
}

// IPC-FASE3 (ADR-IPC-FASE3): `IpcDepositLeg` removed -- the send and
// reply legs deliver the resident cap verbatim now that the reply-only
// rights mint is gone; no leg discriminator remains to carry.

/// IPC-FASE4 (ADR-IPC-FASE4, decision B.7): which consumer a
/// `SYS_SIGNAL` reached — the arm stamps the wake class per variant.
#[derive(Debug, Clone, Copy)]
pub(crate) enum SignalDelivery {
    /// The word accumulated with no waiter reached — the signal
    /// latches for the next `SYS_WAIT`/RECV-entry/bound consult.
    Idle,
    /// A notification wait-queue waiter took the accumulated word —
    /// the standing `notification_bits` + unblock wake (the F-20-7
    /// delivery shape, badge already OR'd). w25-ipc-signal-gen
    /// (F-IPC-1): carries the generation `pop_wait` captured under
    /// the same hold — the post-lock write+wake revalidates
    /// (thread_idx, generation) and a recycled slot drops the
    /// delivery.
    QueueWaiter {
        thread_idx: usize,
        generation: u64,
        word: u64,
    },
    /// The bound TCB was spliced out of an endpoint's RECV queue —
    /// `notification_bits` + `ipc_notified` + deadline disarm; the
    /// resumed RECV reports the signal class. w25-ipc-signal-gen
    /// (F-IPC-1): the generation is the bound pairing's incarnation
    /// the consult validated under the hold.
    BoundWaiter {
        thread_idx: usize,
        generation: u64,
        word: u64,
    },
}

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
    /// A-D1-1: SharedFrame window objects (GPA-scoped gmem delegations).
    shared_frames: [RegistrySlot<SharedFrameObject>; MAX_REGISTRY_SHARED_FRAMES],
    /// A-D1-8: the narrowed-authority bound ledger `SYS_SHAREDFRAME_PROTECT`
    /// records -- space-level like `root_profiles` (per-window entries would
    /// embed a second install-capacity table in every window object). An
    /// entry persists past the installs it demoted (demote-only
    /// intersects, never re-widens), keys its owner window by the
    /// generation-exact handle, and is evicted when that window is
    /// freed.
    shared_narrowed: [Option<SharedNarrowBound>; MAX_SHARED_NARROWED_BOUNDS],
    /// R0.8 §2.4 (Phase 24.3): the profile each root CNode was created
    /// with -- the `SYS_DEVICE_CLAIM` caller gate (SystemManager only)
    /// and the claim-target-is-a-root check read it. One record per
    /// CNode id; a recycled slot's stale record is evicted on
    /// re-registration, so the bound equals the CNode registry's.
    root_profiles: [Option<RootProfileRecord>; MAX_REGISTRY_CNODES],
    /// R-19-3 §3.7: persistent cursor for the bounded orphan sweep --
    /// flat index over all registry tables, wrapping around.
    orphan_cursor: usize,
}

/// Total registry slots across all eleven tables: the flat index space the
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
    + MAX_REGISTRY_DMA_DOMAINS
    + MAX_REGISTRY_SHARED_FRAMES;

/// R-19-3 §3.7: registry slots visited per destroy-triggered sweep call.
/// Bounded so the destroy path's worst case stays O(budget); the whole
/// registry is covered every `REGISTRY_SLOTS_TOTAL / budget` invocations.
const ORPHAN_SWEEP_BUDGET: usize = 256;

/// EXP-REVOKE-CDT (F-EXP-REV-1): upper bound on the reclaim pass's
/// cascade rounds -- a CNode free drains its contents, whose foreign
/// descendants re-enter as next-round candidates. Termination is
/// guaranteed by the CDT (each round's corpses have strictly dead
/// edges; edges never un-die), but the cap keeps worst-case hold
/// time bounded -- the residue is `retained` + orphan work, never
/// silent.
const REVOKE_CASCADE_ROUNDS: usize = 8;

/// R-19-3 §3.5: the deferred-quiesce queue. Bounded by construction -- at
/// most one entry per `DmaDomain` -- and keyed by registry SLOT ID
/// (ruling 11 / REV-07): a stale generation at the same slot is replaced
/// or purged, never a second entry (§3.11/7's stale-entry drop on drain
/// stays as the second line of defence). Only `DomainNotEligible` pins
/// enqueue; other retained reasons (e.g. `VcpuInFlight`) stay
/// retained-only and are retried by the orphan sweep -- the queue is
/// quiesce-shaped, not a generic retry.
static PENDING_RECLAIM: Mutex<heapless::Vec<(ObjectHandle, PinReason), MAX_DMA_DOMAINS>> =
    Mutex::new(heapless::Vec::new());

/// R-19-3 §3.11/5: drain re-entrance guard -- checked, never blocked on.
/// The drain itself re-enters `CAP_SPACE` per entry to free, so a drain
/// must never run from inside a reclaim pass (or an IRQ handler).
static DRAINING: AtomicBool = AtomicBool::new(false);

/// REV-03 / ruling 10-11: generic orphan-work signal. Set whenever
/// reclaim work is deferred outside the domain quiesce queue: a
/// candidate/worklist push truncated, a non-domain pin retained an
/// object, an enqueue was refused, or a sweep/drain retained something.
/// Cleared only when a drain-side sweep completes a full registry
/// revolution retaining nothing -- until then every ratified drain point
/// keeps sweeping.
///
/// NEW-3: the signal is one atomic word -- bit 0 = pending, the rest an
/// epoch. Setters (`mark_orphan_work`) CAS pending|=1 AND epoch+=1
/// atomically, so a set can never land between a drainer's
/// revolution-start snapshot and its clean-revolution clear: the clear
/// is a `compare_exchange` on the snapshot and fails if any set ran
/// meanwhile (behind the cursor included -- SMP-safe).
static ORPHAN_STATE: AtomicU64 = AtomicU64::new(0);

/// F-L4-RECLAIM-1 (evidence only): monotonic sweep counter. Until this
/// existed the orphan sweep ran silently, so "does the 512-cap deferral
/// actually drain, and over how many passes" was unanswerable from a boot
/// log -- the drain was only ever visible as the loud truncation line.
static ORPHAN_SWEEP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Signal deferred orphan work -- set the pending bit and bump the epoch
/// in a single CAS so the mark is atomic with the epoch.
fn mark_orphan_work() {
    let _ = ORPHAN_STATE.fetch_update(
        Ordering::AcqRel,
        Ordering::Acquire,
        |state| Some((state | 1).wrapping_add(2)),
    );
}

/// NEW-3 test seam (host only): inject a mid-revolution set inside the
/// drain loop -- the revolution's clean-clear CAS must fail and the
/// pending bit must survive.
#[cfg(test)]
static TEST_ORPHAN_MIDREV: AtomicBool = AtomicBool::new(false);

/// REV-09 test seams (host only): force a `reclaim_pass` internal error
/// and a free-helper refusal -- both must surface as retained work, never
/// clean success.
#[cfg(test)]
static TEST_RECLAIM_PASS_ERR: AtomicBool = AtomicBool::new(false);
#[cfg(test)]
static TEST_FREE_HELPER_FAIL: AtomicBool = AtomicBool::new(false);

/// REV-07: the enqueue reports its outcome -- a dropped push is never
/// silent, and slot-keyed occupancy distinguishes "same entry" from
/// "replaced a stale generation".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EnqueueOutcome {
    /// Fresh entry queued.
    Queued,
    /// The exact handle is already queued.
    AlreadyQueued,
    /// The slot held an entry for a different generation -- replaced in
    /// place (the old one was stale by construction of the callers, which
    /// only enqueue generation-verified handles).
    ReplacedStale,
    /// Queue capacity refused -- `ORPHAN_STATE` is marked so the
    /// generic sweep becomes the fallback.
    CapacityRefused,
}

/// R-19-3 §3.5: queue a retained domain for the deferred kernel quiesce.
/// Occupancy is keyed by `handle.id` -- one entry per registry slot.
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
    // REV-08: an entry claimed by an in-flight drainer is owned work --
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

/// REV-08 / ruling 12: the claimed in-flight set -- an entry leaves the
/// queue only through a claim and lives here until its drainer commits
/// or re-enqueues it. One entry per slot id; a claimed entry is never
/// re-claimed by a second drainer (`DRAINING` + this set together).
static CLAIMED_RECLAIM: Mutex<heapless::Vec<ObjectHandle, MAX_DMA_DOMAINS>> =
    Mutex::new(heapless::Vec::new());

/// G-19-1 / R-20-1: the reclaim thread's claimed-work queue -- the
/// caller-side claim pass (the doors' "claim + enqueue only" half)
/// hands `DmaDomainClaim` snapshots here, and the reclaim thread runs
/// the unlocked bodies and revalidation passes from it. Bounded == the
/// domain table: an entry per slot, a claim can never outnumber slots,
/// so a push cannot fail. Acquired only bare -- never nested under
/// `CAP_SPACE` or `PENDING_RECLAIM` -- so it adds no lock-order edge.
static RECLAIM_WORK: Mutex<heapless::Vec<(ObjectHandle, DmaDomainClaim), MAX_DMA_DOMAINS>> =
    Mutex::new(heapless::Vec::new());

/// G-19-1 / R-20-1: the reclaim thread's wake flag. The producer stores
/// it then unblocks; the thread's `block_current_unless` consults it
/// under the same queue hold that publishes `BlockedOnReclaim`, so a
/// signal landing between the thread's last round and its park can
/// never be lost. Cleared at each round top -- an over-signalled round
/// is a bounded re-scan, never a wedge.
static RECLAIM_WAKEUP: AtomicBool = AtomicBool::new(false);

/// G-19-1: how many times the thread has been signalled -- the host
/// harness's observable of the door's kick (no scheduler exists there).
static RECLAIM_SIGNALS: AtomicU64 = AtomicU64::new(0);

/// F-PC-4 (fix-w25-pmm-cdt): how many times a `dma_ref_count`
/// decrement hit the 0 floor -- the count a masked over-decrement
/// used to hide. Bounded observability like `parked_frees`: the
/// caller-visible count never wraps, and every masked hit is named.
static DMA_REF_FLOOR_HITS: AtomicU64 = AtomicU64::new(0);

/// G-19-1: the reclaim thread's TCB slot -- `usize::MAX` until
/// `spawn_reclaim_thread` publishes it. Door drain points before the
/// publish keep the inline drain (the R-20-1 addendum's carve-out: the
/// software-only body remains lawful in the caller context; in
/// production no door can run before the spawn anyway).
static RECLAIM_THREAD_IDX: AtomicUsize = AtomicUsize::new(usize::MAX);

/// G-19-1 test seam (host only): pretend the thread is spawned so the
/// door's R-20-1 split (claim+enqueue → signal) is exercised verbatim --
/// the harness then runs the thread's round explicitly.
#[cfg(test)]
static TEST_RECLAIM_SPAWNED: AtomicBool = AtomicBool::new(false);

/// REV-07: ownership cleanup -- every path that frees a domain purges the
/// slot's entries from both reclaim sets so a stale handle never
/// outlives the object it named. G-19-1: RECLAIM_WORK is deliberately
/// NOT scrubbed here -- this purge runs under CAP_SPACE on the free
/// paths, so touching the work queue would mint a CAP_SPACE →
/// RECLAIM_WORK edge and break its zero-edge invariant. A stale work
/// entry is already safe: the body's quiesce mutates only the snapshot,
/// and `complete_drain_entry` re-checks `slot_matches_handle`
/// generation-exactly, so a freed or recycled slot's entry drops
/// harmlessly when the thread pops it.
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

/// Roll back a claim whose hand-off the bounded queue refused: remove
/// the claimed-set entry so the handle is not stranded, and arm the
/// orphan sweep so the slot re-drives generically on the next round
/// (the REV-03 fallback for work with no queue entry). Unreachable
/// while the work queue and the claimed set share the
/// `MAX_DMA_DOMAINS` bound -- a queued entry still holds its
/// claimed-set slot -- but never a silent strand if the bound is
/// broken.
fn unclaim_reclaim(handle: ObjectHandle) {
    {
        let mut claimed = CLAIMED_RECLAIM.lock();
        if let Some(pos) = claimed.iter().position(|h| *h == handle) {
            claimed.swap_remove(pos);
        }
    }
    mark_orphan_work();
}

/// REV-08 / ruling 12: a claimed drain entry's quiesce snapshot -- the
/// ONLY state the unlocked body may see or mutate. `pre_lifecycle` is
/// the observed state the commit step compares before writeback, so a
/// concurrent transition (e.g. a fault quarantine) is never clobbered.
/// G-19-1: `pub(crate)` -- the claim pass returns snapshots to the door
/// caller which hands them to the thread's work queue; the fields stay
/// module-private (the body/complete steps are the only readers).
pub(crate) struct DmaDomainClaim {
    /// Lifecycle observed at claim time.
    pre_lifecycle: crate::dma_domain::DmaDomainLifecycle,
    /// `!domain.attached_devices.is_empty()` at claim time.
    has_attached_devices: bool,
    /// Already teardown-eligible at claim -- the body is skipped.
    already_eligible: bool,
    /// Lifecycle the commit step writes back.
    post_lifecycle: crate::dma_domain::DmaDomainLifecycle,
    /// Containment flag the commit step writes back.
    post_containment_confirmed: bool,
    /// P35.2 (the milestone arm): `Some` when the hardware quiesce leg
    /// already ran at claim time -- inside `claim_drain_entry` under the
    /// caller's CAP_SPACE hold (CAP_SPACE → SMOKE_MANAGER, the
    /// `drain_faults` precedent; DQ-35-2(a)). The unlocked step consumes
    /// the verdict verbatim, never re-decides it.
    hardware_quiesce: Option<Result<(), DmaDomainError>>,
}

/// What `claim_drain_entry` decided for a popped queue entry.
enum ClaimOutcome {
    /// Stale generation or re-authorized -- the entry drops quietly.
    Drop,
    /// Live but not quiesceable right now -- re-enqueue for a later
    /// retry (the popped entry is never lost).
    Retain,
    /// Claimed into the in-flight set -- the caller runs the unlocked
    /// quiesce on this snapshot with no `CAP_SPACE` held.
    Claimed(DmaDomainClaim),
}

/// Ruling 12 quiesce body: takes ONLY a claimed snapshot -- never the
/// cap space -- so "no `CAP_SPACE`" is compile-time, not conventional
/// (the signature has no `&mut CapabilitySpace` and the body cannot
/// lock it). The body MUST stay non-blocking: no waits, no polls, no
/// hardware I/O -- P35-R2 keeps it that way: the milestone arm's
/// hardware leg lives in `quiesce_attached_hardware_leg` and runs in
/// the door-boundary callers (DQ-35-2(a) dispositions G-19-1 -- the
/// `drain_faults` MMIO precedent), never inside this body.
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
    // The hardware leg lives in the milestone callers (P35-R2 -- never
    // inside this body); without it, any attached device is unprovable
    // and therefore fail-closed -- the software-model refusal is
    // byte-identical on every non-milestone build.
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

/// Phase 35.2 (P35-R2 + DQ-35-2(a)): the `has_attached_devices` arm's
/// hardware leg -- `iommu::quiesce_domain_devices` over the domain's
/// stamped DID (`iommu_domain` -- the attach path's proof that the DID
/// was programmed). Called door-side (`kernel_quiesce_dma_domain`) or
/// claim-side (`claim_drain_entry`); both run under the caller's
/// CAP_SPACE hold, so the leg's SMOKE_MANAGER take keeps the
/// CAP_SPACE → SMOKE_MANAGER order verbatim -- never inside
/// `kernel_quiesce_dma_domain_unlocked`, which stays the pure software
/// transition.
///
/// Terminals are honest-or-absent: proof (`Ok`) writes `terminal` +
/// `containment_confirmed` -- `Quiesced` at the §3.2 door,
/// `Quarantined` in the drain (the shared CE-clear sequence IS the
/// quarantine posture); any failure -- the leg's `Err`, or an attached
/// domain with no stamped DID (unprovable by construction) -- writes
/// the byte-identical `Quarantined` + unconfirmed terminal.
///
/// m-35-3: the closing `drain_faults` pass P35-R2's proof names rides
/// the caller's own CAP_SPACE hold (`space`) -- consumed here, right
/// after the leg and before the door commits the terminal.
#[cfg(all(
    not(test),
    feature = "iommu-program",
    feature = "virtio",
    feature = "r02b-i1-logical-topology"
))]
fn quiesce_attached_hardware_leg(
    claim: &mut DmaDomainClaim,
    iommu_did: Option<u16>,
    terminal: crate::dma_domain::DmaDomainLifecycle,
    space: &mut CapabilitySpace,
) -> Result<(), DmaDomainError> {
    let result = match iommu_did {
        Some(did) => {
            crate::iommu::quiesce_domain_devices(crate::iommu::DmaDomainId(did))
                .map(|_| ())
                .map_err(map_iommu_error)
        }
        // The DID stamp precedes every attachment record, so `None` is
        // unreachable by construction -- typed as an absent domain rather
        // than silently widened to a vacuous success.
        None => Err(map_iommu_error(crate::iommu::IommuError::DomainNotFound)),
    };
    // P35-R2 + m-35-3: the ratified proof's closing conjunct -- the
    // door-side drain pass consumes FRCD records raised by DMA posted
    // in the CE-clear window (the n-34-2 unfenceable class) through
    // this same CAP_SPACE hold, so a delivered fault walks the domain
    // while it still reads its pre-state -- before the terminal
    // commits -- instead of churning the proven terminal post-commit.
    let _ = crate::iommu::drain_faults_for_space(space);
    match result {
        Ok(()) => {
            claim.post_lifecycle = terminal;
            claim.post_containment_confirmed = true;
        }
        Err(_) => {
            claim.post_lifecycle = crate::dma_domain::DmaDomainLifecycle::Quarantined;
            claim.post_containment_confirmed = false;
        }
    }
    result
}

/// R0.7 25.10: fold an `IommuError` from the attach/detach hardware leg
/// into a `DmaDomainError` -- coverage/capability absences stay
/// `UnsupportedBackend`, state and guard failures are `InvalidState`, a
/// full manager pool is `RegistryFull`.
// w9-iommu-nested-shadow: widened to `any(test, ...)` -- the door's
// cfg(test) FL leg calls the real `map_domain_fl` and needs the same
// typed-error fold the production arm uses.
// F-DMA-4 (audit-dma-1): widened once more to `any(test, iommu)` --
// `dma_domain_unmap`'s drain-fold lives under the wider gate.
#[cfg(any(test, feature = "iommu"))]
fn map_iommu_error(err: crate::iommu::IommuError) -> DmaDomainError {
    match err {
        crate::iommu::IommuError::UnsupportedIommu => DmaDomainError::UnsupportedBackend(
            "no IOMMU unit covers this device",
        ),
        crate::iommu::IommuError::ConflictingIommuCoverage => {
            DmaDomainError::UnsupportedBackend("conflicting IOMMU scopes claim this device")
        }
        crate::iommu::IommuError::ProgramGuardFailed => DmaDomainError::InvalidState(
            "VT-d program guard refused (domain-id width, table shape, or unit state)",
        ),
        crate::iommu::IommuError::HardwareTimeout => {
            DmaDomainError::InvalidState("VT-d register programming timed out")
        }
        crate::iommu::IommuError::UnsafeToEnable => {
            DmaDomainError::InvalidState("VT-d unit failed its enable guards")
        }
        crate::iommu::IommuError::CapacityFull => {
            DmaDomainError::RegistryFull("IOMMU manager pools are full")
        }
        crate::iommu::IommuError::DomainNotFound => {
            DmaDomainError::InvalidState("domain id does not name a live IOMMU domain")
        }
        _ => DmaDomainError::InvalidState("IOMMU operation failed"),
    }
}

/// A-D1-11: the `SYS_SHAREDFRAME_DMA_PROGRAM` record's packed-BDF
/// encoding (`segment<<16 | bus<<8 | device<<3 | function`) -- one
/// member's context-table identity in 32 bits.
#[cfg(any(test, feature = "iommu-program"))]
fn pack_dma_device_bdf(bdf: crate::pci::device::Bdf) -> u32 {
    (u32::from(bdf.segment) << 16)
        | (u32::from(bdf.bus) << 8)
        | (u32::from(bdf.device) << 3)
        | u32::from(bdf.function)
}

/// A-D1-11: the mirror decode -- a recorded member back into its Bdf.
/// w9-iommu-nested-shadow: widened to `any(test, ...)` -- the door's
// cfg(test) member-iteration legs (commit-plant, narrow re-plant) walk
// the recorded device-set under test too.
#[cfg(any(feature = "iommu-program", test))]
fn unpack_dma_device_bdf(packed: u32) -> crate::pci::device::Bdf {
    crate::pci::device::Bdf {
        segment: (packed >> 16) as u16,
        bus: (packed >> 8) as u8,
        device: ((packed >> 3) & 0x1f) as u8,
        function: (packed & 0x7) as u8,
    }
}

/// F-16 (19.18b) / R0.7 25.10: the detach hardware leg --
/// `iommu::detach_and_deprogram_device` quiesces `bdf`'s DMA (context
/// entry re-pointed to the blocked posture), drops its IRTE, issues the
/// 25.5 domain-scoped invalidation on the covering unit, and only then
/// re-points the assignment bookkeeping to the blocked domain. `iommu_did`
/// is the domain's materialized VT-d id -- the record's proof that the
/// attach path programmed it. Fail-closed: an uncovered/conflicting
/// device or a record that names a different domain refuses before any
/// state moves.
#[cfg(feature = "iommu-program")]
#[allow(dead_code)] // production callers are all(iommu-program, virtio, r02b-i1)
fn dma_detach_repoint_proven(bdf: Bdf, iommu_did: u16) -> Result<(), DmaDomainError> {
    #[cfg(not(test))]
    {
        crate::iommu::detach_and_deprogram_device(crate::iommu::DmaDomainId(iommu_did), bdf)
            .map_err(map_iommu_error)
    }
    // Host harness: `crate::iommu` mounts only the pure modules -- there is
    // no MMIO target to quiesce against, so the leg stays fail-closed and
    // the record keeps its authority.
    #[cfg(test)]
    {
        let _ = (bdf, iommu_did);
        Err(DmaDomainError::UnsupportedBackend(
            "device detach requires a real VT-d unit -- host harness has none",
        ))
    }
}

/// REV-03/NEW-3: bounded orphan sweep tail -- a fresh `CAP_SPACE` hold per
/// iteration, epoch-conditional pending clear. Caller must hold no
/// `CAP_SPACE` -- each sweep acquires and drops its own hold.
fn bounded_orphan_sweep_tail() -> usize {
    let mut freed = 0usize;
    let mut visits = 0usize;
    let mut clean = 0usize;
    // NEW-3: the epoch snapshot at revolution start -- the CAS clear only
    // succeeds when no setter ran meanwhile (a mid-revolution set bumps
    // the epoch and the pending bit survives for the next revolution).
    let mut rev_epoch = ORPHAN_STATE.load(Ordering::Acquire);
    while visits < REGISTRY_SLOTS_TOTAL && (ORPHAN_STATE.load(Ordering::Acquire) & 1) != 0 {
        let sweep = {
            let mut space = CAP_SPACE.lock();
            space.orphan_sweep(ORPHAN_SWEEP_BUDGET)
        };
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
    freed
}

/// R-19-3 §3.5: opportunistic drain (ruling 5, option 3). Runs at the top
/// of `SYS_CNODE_REVOKE` / `SYS_PROCESS_EXIT`, BEFORE either takes
/// `CAP_SPACE` -- never from a reclaim pass and never from an interrupt
/// handler (§3.11/5). Per entry: pop → §3.2 quiesce sequence → re-enter
/// `CAP_SPACE` to free. P35.2: under the milestone arm an attached
/// domain's quiesce is the hardware leg, run inside `claim_drain_entry`
/// under the claim's own CAP_SPACE hold (DQ-35-2(a) -- the door-boundary
/// `drain_faults` precedent); the claim snapshot carries its verdict.
/// A quiesce failure leaves `Quarantined` with `containment_confirmed = false`,
/// which the existing A-16-5 gate already treats as a bounded leak.
pub(crate) fn drain_pending_reclaim() -> usize {
    if DRAINING.swap(true, Ordering::Acquire) {
        return 0;
    }
    let mut freed = 0usize;
    // Drain the entries present at call start into a batch first -- a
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
        // REV-08 / ruling 12 -- (a) CLAIM under CAP_SPACE: revalidate the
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
        // (b) QUIESCE with NO CAP_SPACE held -- the body sees only the
        // claimed snapshot. 35.2: the milestone arm's hardware leg ran
        // at claim time inside `claim_drain_entry` (under that hold's
        // CAP_SPACE → SMOKE_MANAGER order); the snapshot carries the
        // verdict and this step consumes it -- every other claim keeps
        // the pure software transition.
        let quiesced = snapshot.already_eligible
            || match snapshot.hardware_quiesce {
                Some(result) => result.is_ok(),
                None => kernel_quiesce_dma_domain_unlocked(&mut snapshot).is_ok(),
            };
        // (c) REACQUIRE + REVALIDATE + FREE under CAP_SPACE.
        let done = {
            let mut space = CAP_SPACE.lock();
            space.complete_drain_entry(handle, snapshot, quiesced)
        };
        if done {
            freed += 1;
        }
    }
    // REV-03: generic orphan progress -- the pre-spawn door context's tail.
    freed += bounded_orphan_sweep_tail();
    // F-L4-RECLAIM-1 (evidence only): one line per drain invocation -- the
    // driver-level probe. `sweeps_done` is the monotonic sweep count, so a
    // constant value across invocations means the orphan tail loop never
    // ran (pending bit never observed set), while a rising value means it
    // did and the per-sweep lines will say what it found.
    crate::serial_println!(
        "[RECLAIM] drain-invocation pending={} sweeps_done={} freed={}",
        ORPHAN_STATE.load(Ordering::Acquire) & 1,
        ORPHAN_SWEEP_SEQ.load(Ordering::Acquire),
        freed
    );
    DRAINING.store(false, Ordering::Release);
    freed
}

// ─── G-19-1 / R-20-1: the dedicated kernel reclaim thread ────────────

/// Whether the reclaim thread exists -- true once `spawn_reclaim_thread`
/// has published its TCB slot. The doors' drain step splits on it.
pub(crate) fn reclaim_thread_spawned() -> bool {
    if RECLAIM_THREAD_IDX.load(Ordering::Acquire) != usize::MAX {
        return true;
    }
    #[cfg(test)]
    if TEST_RECLAIM_SPAWNED.load(Ordering::Acquire) {
        return true;
    }
    false
}

/// Wake the reclaim thread: flag first (a racing check→park consults it
/// under the same queue hold that publishes `BlockedOnReclaim`), then
/// the scheduler kick when a slot is published. On the host harness
/// there is no scheduler -- the flag/count are the observable the pins
/// assert in place of a real wake.
fn signal_reclaim_thread() {
    RECLAIM_WAKEUP.store(true, Ordering::Release);
    RECLAIM_SIGNALS.fetch_add(1, Ordering::AcqRel);
    let idx = RECLAIM_THREAD_IDX.load(Ordering::Acquire);
    if idx != usize::MAX {
        crate::sched::scheduler::unblock_thread(idx);
    }
}

/// Hand a claimed batch to the thread's work queue and wake it. Called
/// ONLY with an empty hold-stack -- `RECLAIM_WORK` is acquired bare, so
/// the claim→body split grows no lock-order edge (R0.10's verified
/// set stays closed).
fn hand_claims_to_thread(
    claimed: heapless::Vec<(ObjectHandle, DmaDomainClaim), MAX_DMA_DOMAINS>,
) -> usize {
    let mut handed = 0usize;
    let mut refused: heapless::Vec<ObjectHandle, MAX_DMA_DOMAINS> =
        heapless::Vec::new();
    {
        let mut work = RECLAIM_WORK.lock();
        for (handle, claim) in claimed {
            if work.push((handle, claim)).is_err() {
                let _ = refused.push(handle);
            } else {
                handed += 1;
            }
        }
    }
    // Bounded == the claimed set, so a refusal cannot fire today --
    // but a violated bound must not strand the claim. Roll each
    // refused handle back OUTSIDE the work hold: the claimed-set
    // entry is released and the orphan sweep re-drives the slot.
    for handle in refused {
        unclaim_reclaim(handle);
    }
    if handed > 0 {
        signal_reclaim_thread();
    } else if (ORPHAN_STATE.load(Ordering::Acquire) & 1) != 0 {
        // F-L4-RECLAIM-1 (evidence only): orphan-only work must not wake the
        // reclaim thread (F-L4-RECLAIM-2). `drain_pending_reclaim_via_thread`
        // runs `bounded_orphan_sweep_tail` on the door bare right after this
        // returns when the pending bit is still set -- progress without a wake.
        crate::serial_println!(
            "[RECLAIM] orphan pending, no thread wake (handed=0; door sweeps next, sweeps_done={})",
            ORPHAN_SWEEP_SEQ.load(Ordering::Acquire)
        );
    }
    handed
}

/// G-19-1 / R-20-1: the door drain step. With the thread spawned the
/// caller keeps claim + enqueue only -- the ratified caller half -- and
/// the thread performs the unlocked body and the revalidation pass
/// (`reclaim_thread_round`); the door returns without touching a body.
/// Before the spawn the R-20-1 addendum's carve-out applies -- the
/// software-only body stays lawful in the caller context -- so the
/// legacy inline drain runs.
pub(crate) fn drain_pending_reclaim_via_thread() {
    if !reclaim_thread_spawned() {
        drain_pending_reclaim();
        return;
    }
    // CLAIM under CAP_SPACE -- verbatim the caller-side half of the
    // ratified drain: batch-pop under the queue hold, per-entry claim
    // (stale→Drop, retain→re-enqueue inside the hold per E9).
    let claimed = CAP_SPACE.lock().claim_reclaim_batch();
    // ENQUEUE + WAKE bare -- no hold is live here, so RECLAIM_WORK and
    // the scheduler kick add no edge.
    let _ = hand_claims_to_thread(claimed);
    // Orphan-only deferrals (e.g. drain truncation with handed == 0) must
    // not wake the reclaim thread -- that relocates the sweep into a
    // context that wedged (F-L4-RECLAIM-2). The pre-spawn host was this
    // door/caller step, still bare after the hand returns.
    if (ORPHAN_STATE.load(Ordering::Acquire) & 1) != 0 {
        let _ = bounded_orphan_sweep_tail();
    }
}

/// G-19-1 / R-20-1: one reclaim-thread round -- the deferred half of
/// `drain_pending_reclaim`'s rhythm verbatim, run OUTSIDE any
/// syscall/IF=0 context on the reclaim thread. Each claimed entry runs
/// (b) quiesce UNLOCKED on its snapshot -- the milestone arm's claim-side
/// verdict consumed identically -- then (c) revalidate + free under
/// CAP_SPACE. The REV-03 bounded orphan sweep tail rides the round with
/// NEW-3's epoch-conditional clear. A complete's re-enqueue waits for
/// the next door: the bounded poll never spins inside the thread.
fn reclaim_thread_round() -> usize {
    // F-L4-RECLAIM-1 (evidence only): orphan-only deferrals sweep on the
    // door after `hand_claims_to_thread`; this line is when a handed batch
    // woke a round and the thread also runs the shared tail afterward.
    crate::serial_println!(
        "[RECLAIM] thread round pending={} sweeps_done={}",
        ORPHAN_STATE.load(Ordering::Acquire) & 1,
        ORPHAN_SWEEP_SEQ.load(Ordering::Acquire)
    );
    // F-EXPIRQ-REV-3: the reclaim thread runs IF=1, so it is a standing
    // preemption vector for the old in-ISR delivery -- it is also a
    // guaranteed progress point, so it drains the deferred queue first.
    crate::syscall::drain_pending_irq_deliveries();
    let mut freed = 0usize;
    loop {
        // The pop's guard must drop before the body -- the work
        // queue and CAP_SPACE share no legal hold pair, so a guard
        // held across the complete's CAP_SPACE.lock() would mint a
        // reversed edge (rank 70 held over a rank-10 acquire) under
        // the order monitor.
        let popped = { RECLAIM_WORK.lock().pop() };
        let Some((handle, mut snapshot)) = popped else {
            break;
        };
        // (b) QUIESCE with NO CAP_SPACE held -- the claim's verdict
        // consumed verbatim from `drain_pending_reclaim`.
        let quiesced = snapshot.already_eligible
            || match snapshot.hardware_quiesce {
                Some(result) => result.is_ok(),
                None => kernel_quiesce_dma_domain_unlocked(&mut snapshot).is_ok(),
            };
        // (c) REACQUIRE + REVALIDATE + FREE under CAP_SPACE -- the
        // ruling's "later revalidation pass re-observes completion
        // generation-exactly".
        let done = {
            let mut space = CAP_SPACE.lock();
            space.complete_drain_entry(handle, snapshot, quiesced)
        };
        if done {
            freed += 1;
        }
    }
    // REV-03/NEW-3: the same bounded orphan sweep tail as the door inline
    // drain -- still runs here when handed work woke a round.
    freed += bounded_orphan_sweep_tail();
    freed
}

/// G-19-1 / R-20-1: the reclaim thread's entry -- the first kernel
/// service thread. Two first-entry duties before the loop: publish the
/// save point (the trampoline calls `clear_last_switched_out` -- a thread
/// parked at first switch needs the snapshot bookkeeping done), then
/// `sti`: `switch_to` inherits the switcher's RFLAGS and every syscall
/// context runs IF=0 (F-22-12), so the thread must drop to IF=1 itself --
/// the audit's whole point is reclaim running in an IF=1 non-IRQ
/// context, and a kernel thread that forgot `sti` would run IF=0
/// forever.
#[cfg(not(test))]
extern "C" fn reclaim_thread_main() -> ! {
    crate::sched::scheduler::clear_last_switched_out();
    // SAFETY: `sti` -- privileged op; operands/options declare the effects.
    unsafe {
        core::arch::asm!("sti", options(nomem, nostack));
    }
    crate::serial_println!("[RECLAIM] thread online (IF=1, non-IRQ)");
    loop {
        // Consume any signal that raced ahead of the round -- the flag
        // is the edge, not the wake.
        RECLAIM_WAKEUP.store(false, Ordering::Release);
        let _ = reclaim_thread_round();
        // Park unless a signal landed meanwhile -- the flag consult
        // rides the same hold that publishes the blocked state.
        crate::sched::scheduler::block_current_unless(
            &RECLAIM_WAKEUP,
            crate::sched::tcb::ThreadState::BlockedOnReclaim,
        );
    }
}

/// G-19-1 / R-20-1: spawn the reclaim thread -- a `create_kernel_thread`
/// before `sched::scheduler::start()`, so no door can run before the
/// publish (the first syscall exists only after scheduling starts).
#[cfg(not(test))]
pub(crate) fn spawn_reclaim_thread() {
    let idx = crate::sched::scheduler::create_kernel_thread("reclaim", 128, reclaim_thread_main)
        .expect("[RECLAIM] kernel thread slot exhausted at boot (MAX_THREADS=256)");
    crate::serial_println!("[RECLAIM] spawned kernel reclaim thread idx={idx}");
    RECLAIM_THREAD_IDX.store(idx, Ordering::Release);
}

/// G-19-1 host seams -- the harness's observables for the door's
/// enqueue+signal half (no scheduler exists there; the flag, the count,
/// and the work queue are the evidence).
#[cfg(test)]
pub(crate) fn test_set_reclaim_thread_spawned(v: bool) {
    TEST_RECLAIM_SPAWNED.store(v, Ordering::Release);
}
#[cfg(test)]
pub(crate) fn test_reclaim_wakeup() -> bool {
    RECLAIM_WAKEUP.load(Ordering::Acquire)
}
#[cfg(test)]
pub(crate) fn test_reclaim_signals() -> u64 {
    RECLAIM_SIGNALS.load(Ordering::Acquire)
}
#[cfg(test)]
pub(crate) fn test_reclaim_work_len() -> usize {
    RECLAIM_WORK.lock().len()
}
#[cfg(test)]
pub(crate) fn test_clear_reclaim_work() {
    RECLAIM_WORK.lock().clear();
    RECLAIM_WAKEUP.store(false, Ordering::Release);
    RECLAIM_SIGNALS.store(0, Ordering::Release);
    TEST_RECLAIM_SPAWNED.store(false, Ordering::Release);
}
/// Host mirror of the thread's round -- runs the same pop→unlocked
/// body→revalidate→sweep rhythm over the harness's global CAP_SPACE so
/// pins can drain what the door queued.
#[cfg(test)]
pub(crate) fn reclaim_thread_round_for_test() -> usize {
    reclaim_thread_round()
}

// ─── R0.8 §2 / R0_E1 §3.7 row 70: SYS_DEVICE_CLAIM (Phase 24.3) ─────

/// The typed failure surface of `SYS_DEVICE_CLAIM` (R0_E1 §3.7 row 70).
/// `CapPlumbing` is the row's generic `u64::MAX` channel -- cptr
/// resolution, rights, and storage-capacity failures -- never conflated
/// with the typed claim errors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ClaimError {
    /// `SYS_ERR_DEVICE_UNKNOWN` -- no inventory record for the target.
    Unknown,
    /// `SYS_ERR_DEVICE_CLAIMED` -- a live generation owns the device
    /// (§2.6: under ANY root -- a same-root duplicate is CLAIMED, not
    /// idempotent success).
    Claimed,
    /// `SYS_ERR_DEVICE_INDETERMINATE` -- a prior generation's revoke
    /// cleanup is unconfirmed (GCP-6 §4.3).
    Indeterminate,
    /// `SYS_ERR_DEVICE_FAILED` -- terminal lifecycle state (§4.1).
    Failed,
    /// `SYS_ERR_CLAIM_INVALID` -- malformed claim encoding, a caller
    /// without the SystemManager profile, a non-root target CNode, or
    /// a bad slot window / unusable anchor slot (the ABI row's own
    /// enumeration).
    Invalid(&'static str),
    /// `u64::MAX` -- cap/rights plumbing failures.
    CapPlumbing(&'static str),
}

impl ClaimError {
    /// The §3.7 row-70 return value.
    pub(crate) fn as_return_code(self) -> u64 {
        match self {
            Self::Unknown => crate::syscall::SYS_ERR_DEVICE_UNKNOWN,
            Self::Claimed => crate::syscall::SYS_ERR_DEVICE_CLAIMED,
            Self::Indeterminate => crate::syscall::SYS_ERR_DEVICE_INDETERMINATE,
            Self::Failed => crate::syscall::SYS_ERR_DEVICE_FAILED,
            Self::Invalid(_) => crate::syscall::SYS_ERR_CLAIM_INVALID,
            Self::CapPlumbing(_) => u64::MAX,
        }
    }
}

/// The typed failure surface of `SYS_INTERRUPT_MSI_BIND` (A-36-2, ABI
/// row 77). Every refusal class maps to its own return code -- the vmm
/// distinguishes "no interrupt-remapping posture" from "band full"
/// without probing, and the door NEVER falls back to a compat-format
/// message (P36-R3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MsiBindError {
    /// `SYS_ERR_MSI_IR_ABSENT` -- no covering unit, a non-Intel cover,
    /// IR not armed, or the unit has no IR table.
    IrAbsent,
    /// `SYS_ERR_MSI_BAND_EXHAUSTED` -- the covering unit's IRTE band, the
    /// reserved MSI vector band, or the binding registry has no slot.
    BandExhausted,
    /// `SYS_ERR_MSI_KIND_ABSENT` -- the claim's device record declares no
    /// MSI/MSI-X interrupt source (e.g. an INTx-only device).
    KindAbsent,
    /// `SYS_ERR_DEVICE_UNKNOWN` -- the handle's target is dead or
    /// resolves to no live record (the `device_cfg` polarity).
    Unknown,
    /// `SYS_ERR_CLAIM_INVALID` -- malformed arguments: an out-of-band
    /// table index, an occupied destination slot, or a duplicate
    /// `(claim, table_index)` binding.
    Invalid(&'static str),
    /// `u64::MAX` -- cap/rights plumbing failures, same polarity as
    /// `device_cfg` (dead cap, missing right, foreign claim owner).
    CapPlumbing(&'static str),
}

impl MsiBindError {
    /// The ABI row-77 return value.
    pub(crate) fn as_return_code(self) -> u64 {
        match self {
            Self::IrAbsent => crate::syscall::SYS_ERR_MSI_IR_ABSENT,
            Self::BandExhausted => crate::syscall::SYS_ERR_MSI_BAND_EXHAUSTED,
            Self::KindAbsent => crate::syscall::SYS_ERR_MSI_KIND_ABSENT,
            Self::Unknown => crate::syscall::SYS_ERR_DEVICE_UNKNOWN,
            Self::Invalid(_) => crate::syscall::SYS_ERR_CLAIM_INVALID,
            Self::CapPlumbing(_) => u64::MAX,
        }
    }
}

/// A-EXP-IRQ-1 (row 87): the `SYS_IRQ_CONTROL` refusal alphabet --
/// each variant maps to one typed `SYS_ERR_IRQ_*` code; no generic
/// `u64::MAX` leaks out of this door.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IrqControlError {
    /// `SYS_ERR_IRQ_VECTOR` -- the `vector` arg names no servable
    /// line: outside the IOAPIC window 33..=151 (exceptions <32, the
    /// kernel-owned LAPIC timer 32, the MSI band 152..=167, unrouted
    /// 168..=249, the kernel IPI cluster 250..=254, spurious 255,
    /// >=256).
    Vector(&'static str),
    /// `SYS_ERR_IRQ_BADGE` -- `badge == 0`: a zero-bit signal can
    /// never wake a waiter, so refuse it at bind instead of wedging
    /// the line silently.
    Badge,
    /// `SYS_ERR_IRQ_BOUND` -- the line already has a bound
    /// notification; the per-line handler object is allocated once.
    Bound,
    /// `SYS_ERR_IRQ_DENIED` -- cap/authority/registry refusal: control
    /// cap not `Interrupt`, missing GRANT, or dead CDT edge; the
    /// line outside the control cap's encoded range; the
    /// notification cap wrong type, missing WRITE, or dead;
    /// `out_slot` occupied; the binding registry full; or an
    /// RTE/mint/ownership failure past the gate battery (the binding
    /// is evicted -- no half-committed binds).
    Denied(&'static str),
}

impl IrqControlError {
    /// The ABI row-87 return value.
    pub(crate) fn as_return_code(self) -> u64 {
        match self {
            Self::Vector(_) => crate::syscall::SYS_ERR_IRQ_VECTOR,
            Self::Badge => crate::syscall::SYS_ERR_IRQ_BADGE,
            Self::Bound => crate::syscall::SYS_ERR_IRQ_BOUND,
            Self::Denied(_) => crate::syscall::SYS_ERR_IRQ_DENIED,
        }
    }
}

/// What a successful `SYS_INTERRUPT_MSI_BIND` hands back (A-36-2): the
/// remappable-format message the caller publishes into the device's
/// MSI/MSI-X entry so its writes route through the authored IRTE.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MsiBindOutcome {
    /// `encode_remappable_msi_address(index, false)` -- the 32-bit
    /// message address (the 64-bit write's high dword is zero).
    pub message_addr: u32,
    /// The message data payload -- `VTD_IR_MSI_DATA` (remappable format
    /// carries no data bits).
    pub message_data: u32,
    /// The authored IRTE band index -- journal/debug evidence.
    pub irte_index: u32,
    /// The reserved-band IDT vector the minted cap names -- the
    /// singleton value the door's `Interrupt` cap encodes.
    pub vector: u16,
}

/// The decoded §3.7 packed claim target (RDI).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ClaimTarget {
    /// A device-record target -- `DeviceId` names the inventory record
    /// and is the ownership key.
    Device(DeviceId),
    /// An authority-record target (namespace 2): `id` names the record;
    /// ownership is keyed on
    /// `DeviceId::platform(AUTHORITY_RECORD_NAMESPACE, id)`.
    Authority(u64),
}

impl ClaimTarget {
    /// The `owns(DeviceId, gen)` key for this target -- uniform across
    /// device and authority-record claims.
    fn ownership_key(self) -> DeviceId {
        match self {
            Self::Device(id) => id,
            Self::Authority(record_id) => {
                DeviceId::platform(AUTHORITY_RECORD_NAMESPACE, record_id)
            }
        }
    }
}

/// One §2.2 window entry, in install order.
#[derive(Clone, Copy)]
enum ClaimSlot {
    /// `IoMem` over an exact declared `(phys, 2^size_bits)` window.
    IoMem { phys: u64, size_bits: u8 },
    /// Singleton `Interrupt` cap for one declared ISA line. `authored`
    /// is the record-carried RTE shape (36.5 / A-36-3): `Some` mints it
    /// into the cap's upper `object_ref` dword; `None` (declared-only
    /// fixtures, pre-36.5 records) mints the bare singleton, and the
    /// bind door's fixed edge/high/physical-0 program then stands.
    Interrupt {
        /// The ISA line the cap names.
        line: u16,
        /// The authored redirection config the record carries.
        authored: Option<AuthoredIrqConfig>,
    },
    /// An `Authority` cap of the named grant class (`DEVICE_DMA` for
    /// DMA-scoped devices; the record's own class for namespace-2
    /// claims).
    Authority(AuthorityGrantClass),
    /// The `VirtioDevice` handle -- identity + generation live in the
    /// claim binding. P26-R4 (claim↔handoff join): `handoff_index =
    /// Some(i)` -- the claim target's BDF matched an ACTIVE
    /// `VIRTIO_DEVICES` entry at plan time -- mints the WORKING handle
    /// (`object_ref` = the table index the `SYS_VIRTIO_*` verbs
    /// resolve); `None` keeps the tagged-inert encoding (`object_ref`
    /// = `packed_target | CLAIM_HANDLE_TAG`, for inspection only).
    DeviceHandle { handoff_index: Option<u64> },
}

/// A claim-issued `VirtioDevice` handle with no active handoff-table
/// entry carries the packed claim target under this marker -- bit 48
/// sits inside the input encoding's reserved-zero field, so the stored
/// `object_ref` can never alias a virtio handoff-table index. P26-R4:
/// a claim whose PCI-BDF target names an ACTIVE `VIRTIO_DEVICES` entry
/// mints the working handle instead -- untagged `object_ref` = entry
/// index -- and the tag's absence is exactly how the sweep tells the two
/// encodings apart (`release_swept_handoff_latch`).
const CLAIM_HANDLE_TAG: u64 = 1 << 48;

/// F-VIO-1 residue (lane devhandle): the handoff table frees a revoked
/// slot for reuse (`teardown_device`), but a working `VirtioDevice`
/// handle carries only the raw table index in `object_ref` -- the CDT
/// is NOT walked on teardown, so a stale cap stays live and would
/// resolve to whatever device re-registers at that index. The handle's
/// identity is therefore re-proved at every resolve: the cap's claim
/// binding (when present) must name the device (PCI BDF) the entry now
/// holds, and the bound claim generation must still be the live one.
/// Tagged-inert
/// claim handles (`CLAIM_HANDLE_TAG`) carry the packed target, not an
/// index, and always pass. A non-PCI binding or a vacant slot refuses.
#[cfg(any(feature = "virtio", test))]
pub(crate) fn virtio_handle_names_live_entry(cap: &Capability) -> bool {
    if cap.cap_type != CapType::VirtioDevice {
        return false;
    }
    if cap.object_ref & CLAIM_HANDLE_TAG != 0 {
        return true;
    }
    // An unbound edge carries no claim identity to compare (production
    // mints -- SYS_VIRTIO_BIND and the claim mint -- always bind; the
    // claim-gated doors `device_cfg`/`msi_bind` additionally refuse an
    // unbound cap outright), so the index-only legacy resolve stands.
    let Some((bound_dev, bound_gen)) = (if cap.cdt_node == CDT_NODE_NONE {
        None
    } else {
        ownership::binding_of(cap.cdt_node, cap.cdt_gen)
    }) else {
        return true;
    };
    let DeviceId::Pci(bound) = bound_dev else {
        return false;
    };
    if ownership::owner_of(&DeviceId::Pci(bound)).map(|(g, _)| g) != Some(bound_gen) {
        return false;
    }
    crate::virtio::handoff::with_entry(cap.object_ref, |e| {
        e.bdf.segment == bound.segment()
            && e.bdf.bus == bound.bus()
            && e.bdf.device == bound.device()
            && e.bdf.function == bound.function()
    })
    .unwrap_or(false)
}

/// Non-virtio profiles never mint an index-bearing handle.
#[cfg(not(any(feature = "virtio", test)))]
pub(crate) fn virtio_handle_names_live_entry(_cap: &Capability) -> bool {
    true
}

/// Largest IoMem set a claim can mint: 33.3 bound the PAGE count
/// (every chunk was a page); A-38-1 re-expresses the bound as the
/// CHUNK count of the admitted-granule decomposition
/// (`veridian_shared::ddenv::iomem_chunk_size_bits` -- one
/// `ClaimSlot::IoMem` per maximal {12,21,30} chunk). Sized for the
/// ptgpu program -- a 256 MiB window mints 128 × 2 MiB chunk caps,
/// a <=256 KiB ROM window <=64 page caps, small BARs a few more --
/// a record whose mint count exceeds the budget refuses
/// `ClaimError::Failed` at plan time, never truncates silently.
/// A-M38-2: the budget is the shared contract -- corroborate refuses
/// the same over-budget record at `InventoryPage::resolve`.
const MAX_CLAIM_IOMEM_MINTS: usize =
    veridian_shared::ddenv::CLAIM_IOMEM_MINT_BUDGET as usize;

/// Largest install window a claim can produce: every minted IoMem
/// chunk cap + every IRQ singleton + the DMA authority + the device
/// handle (§2.2).
const MAX_CLAIM_WINDOW: usize = MAX_CLAIM_IOMEM_MINTS + MAX_IRQ_SOURCES + 2;

/// R0.8 Phase 24.3 host-test override: the claim inventory the op
/// resolves (same shape as `B1_TEST_DEVICE_TREE` -- `PHASE2_STATE` is a
/// one-shot `spin::Once` shared with unrelated phase-2 tests).
#[cfg(test)]
pub(crate) static CLAIM_TEST_DEVICE_TREE: Mutex<
    Option<&'static crate::platform::device_tree::DeviceTree<512>>,
> = Mutex::new(None);

/// SEC-02: every MMIO window a carve installed, with the device that
/// authorizes it and the gate policy that applies.
///
/// The §1.3 retype gate consumes THIS, not a slot number: it asks "does
/// the retype window fall inside a window some carve installed, and is
/// that window gated?". A carve added tomorrow publishes here and is
/// covered without the gate learning about it -- and because
/// `PublishedWindow::policy` is a required field, a new carve cannot be
/// silently ungated: it must state `RequireOwnership` or name the reason
/// it is `Exempt`.
static CARVED_WINDOWS: Mutex<reserved_window::PublishedWindows> =
    Mutex::new([None; reserved_window::MAX_PUBLISHED_WINDOWS]);

/// Snapshot of the published set. Copied out so callers never hold this
/// lock while they take the claim tables.
#[must_use]
pub(crate) fn carved_windows() -> reserved_window::PublishedWindows {
    *CARVED_WINDOWS.lock()
}

/// The gated window overlapping `[phys, phys + size)`, if any.
#[must_use]
pub(crate) fn gated_carved_window(
    phys: u64,
    size: u64,
) -> Option<reserved_window::PublishedWindow> {
    reserved_window::gated_overlap(&carved_windows(), phys, size)
}

/// SEC-02 test-only: publish (or clear) a gated reserved-page window so
/// the host suite can exercise the gate's published-window leg. The
/// carves are boot-only and never run under `cfg(test)`, so without this
/// the leg would be covered by inspection rather than by a test.
#[cfg(test)]
pub(crate) fn set_carved_reserved_window_for_test(
    window: Option<reserved_window::ReservedWindow>,
) {
    let mut set: reserved_window::PublishedWindows =
        [None; reserved_window::MAX_PUBLISHED_WINDOWS];
    if let Some(window) = window {
        let _ = reserved_window::publish(
            &mut set,
            reserved_window::PublishedWindow {
                window,
                device_id: reserved_window::RESERVED_PAGE_DEVICE_ID,
                policy: reserved_window::GatePolicy::RequireOwnership,
            },
        );
    }
    *CARVED_WINDOWS.lock() = set;
}

/// The claim inventory: the frozen `DeviceTree` the topology wiring
/// installed (Phase 24.1's authored records). With no inventory
/// installed every lookup is absent -- DEVICE_UNKNOWN -- the fail-closed
/// meaning of "nothing is claimable" (the default kernel profile
/// installs no platform tree).
#[cfg(all(feature = "r02b-i1-logical-topology", not(test)))]
fn claim_inventory_tree() -> Option<&'static DeviceTree<512>> {
    crate::platform::wiring::PHASE2_STATE
        .get()
        .map(|state| &state.device_tree)
}

/// `not(test)` without the topology feature: no inventory exists.
#[cfg(all(not(feature = "r02b-i1-logical-topology"), not(test)))]
fn claim_inventory_tree() -> Option<&'static DeviceTree<512>> {
    None
}

/// `cfg(test)`: the synthetic tree wins; `PHASE2_STATE` (the host
/// mirror mounts `wiring` unconditionally) is the fallback.
#[cfg(test)]
fn claim_inventory_tree() -> Option<&'static DeviceTree<512>> {
    if let Some(tree) = *CLAIM_TEST_DEVICE_TREE.lock() {
        return Some(tree);
    }
    crate::platform::wiring::PHASE2_STATE
        .get()
        .map(|state| &state.device_tree)
}

/// P26-R4 (opt-in provenance): the `VIRTIO_DEVICES` table index a
/// PCI-BDF claim target resolves to -- `Some` only when an ACTIVE
/// registered entry names the same BDF. Every other target (platform
/// records, authority records, PCI devices with a missing/mismatched
/// or inactive entry) yields `None` -- the claim keeps the tagged-inert
/// handle encoding unchanged.
#[cfg(any(feature = "virtio", test))]
fn claim_handoff_index(target: &ClaimTarget) -> Option<u64> {
    let ClaimTarget::Device(DeviceId::Pci(bdf)) = *target else {
        return None;
    };
    crate::virtio::handoff::entry_index_for_bdf(crate::pci::device::Bdf {
        segment: bdf.segment(),
        bus: bdf.bus(),
        device: bdf.device(),
        function: bdf.function(),
    })
    .map(|index| index as u64)
}

/// No handoff table exists on non-virtio profiles -- every claim handle
/// stays tagged-inert.
#[cfg(not(any(feature = "virtio", test)))]
fn claim_handoff_index(_target: &ClaimTarget) -> Option<u64> {
    None
}

/// Decode the packed RDI claim target (§3.7 row 70):
/// `ns<<56 | reserved<<48 | id` -- ns ∈ {0=PCI-BDF, 1=Platform,
/// 2=Authority record} (the twins' `DEVICE_NS_*` consts), bits 55:48
/// reserved-zero, id names the record. Fail-closed on any
/// out-of-contract bit pattern.
pub(crate) fn decode_claim_target(packed: u64) -> Result<ClaimTarget, ClaimError> {
    if (packed >> 48) & 0xFF != 0 {
        return Err(ClaimError::Invalid(
            "claim target reserved bits 55:48 are non-zero",
        ));
    }
    let id = packed & 0xFFFF_FFFF_FFFF;
    match packed >> 56 {
        0 => {
            // PCI packing (§3.7): `bus<<16 | dev<<11 | fn<<8` -- bits
            // 0..8 and 24..48 carry no contract meaning; a non-zero
            // bit there is a malformed target, fail closed.
            if (id & 0xFF) != 0 || (id >> 24) != 0 {
                return Err(ClaimError::Invalid(
                    "claim PCI-BDF id has non-contract bits set",
                ));
            }
            let bdf = PciBdf::new(
                0,
                ((id >> 16) & 0xFF) as u8,
                ((id >> 11) & 0x1F) as u8,
                ((id >> 8) & 0x7) as u8,
            )
            .map_err(|_| ClaimError::Invalid("claim PCI-BDF id is out of range"))?;
            Ok(ClaimTarget::Device(DeviceId::pci(bdf)))
        }
        1 => Ok(ClaimTarget::Device(DeviceId::platform(
            DECLARED_DEVICE_NAMESPACE,
            id,
        ))),
        2 => Ok(ClaimTarget::Authority(id)),
        _ => Err(ClaimError::Invalid("claim target namespace is unknown")),
    }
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
            shared_frames: [const { RegistrySlot::empty() }; MAX_REGISTRY_SHARED_FRAMES],
            shared_narrowed: [None; MAX_SHARED_NARROWED_BOUNDS],
            root_profiles: [None; MAX_REGISTRY_CNODES],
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
                // F-CNODE-1-5: documented-dead arm -- GEN_RETIRED slots
                // are skipped above and generations only ever climb, so
                // `generation == u32::MAX` can never reach this point.
                // Kept as a drift witness for callers grepping the
                // retirement shape.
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
        let handle = Self::alloc_object(&mut self.endpoints, ep)?;
        // a-sch-corr (F-SCH-1-2): stamp the object with its own registry
        // handle so wait-queue links can be bound to -- and revalidated
        // against -- this exact (id, generation).
        if let Some(ep) = self.endpoint_mut(handle.id) {
            ep.set_self_handle(handle);
        }
        Ok(handle)
    }

    fn alloc_notification(&mut self, notif: Notification) -> Result<ObjectHandle, &'static str> {
        let handle = Self::alloc_object(&mut self.notifications, notif)?;
        if let Some(notif) = self.notification_mut(handle.id) {
            notif.set_self_handle(handle);
        }
        Ok(handle)
    }

    fn alloc_tcb(&mut self, tcb: TcbObject) -> Result<ObjectHandle, &'static str> {
        Self::alloc_object(&mut self.tcbs, tcb)
    }

    fn alloc_frame(&mut self, frame: FrameObject) -> Result<ObjectHandle, &'static str> {
        Self::alloc_object(&mut self.frames, frame)
    }

    fn alloc_sharedframe(
        &mut self,
        sf: SharedFrameObject,
    ) -> Result<ObjectHandle, &'static str> {
        Self::alloc_object(&mut self.shared_frames, sf)
    }

    pub(crate) fn cnode(&self, id: u64) -> Option<&CNode> {
        Self::get_object(&self.cnodes, id)
    }

    /// F-20-2: generation-exact owner stamp -- comparisons against a
    /// caller's root handle now match the full identity, so a recycled
    /// CNode at the same index can never alias frame ownership.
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
        // epoch -- so the slot's next generation is computed before the
        // object is constructed (mirrors `alloc_object`, two-phase).
        for (i, slot) in self.dma_domains.iter_mut().enumerate() {
            if slot.object.is_some() || slot.generation == GEN_RETIRED {
                continue;
            }
            let Some(next) = slot.generation.checked_add(1) else {
                // F-CNODE-1-5: documented-dead arm -- GEN_RETIRED slots
                // are skipped above and generations only ever climb, so
                // `generation == u32::MAX` can never reach this point.
                // Kept as a drift witness for callers grepping the
                // retirement shape.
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

    fn ensure_root_cdt_node(cap: &mut Capability) -> Result<(), &'static str> {
        if cap.cdt_node != CDT_NODE_NONE {
            return Ok(());
        }
        let Some((root, generation)) = CDT.lock().create_root() else {
            return Err("failed to allocate CDT root node");
        };
        cap.cdt_node = root;
        cap.cdt_gen = generation;
        Ok(())
    }

    /// R-19-1 (§1.7): the parent edge is checked generation-exact so a
    /// recycled node id can never be used as a new derivation root.
    fn derive_cdt_node(parent: u32, parent_gen: u32) -> Result<(u32, u32), &'static str> {
        let mut cdt = CDT.lock();
        if !cdt.is_valid_at(parent, parent_gen) {
            return Err("source capability has invalid CDT node");
        }
        cdt.derive(parent).ok_or("failed to derive CDT node")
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
            TableId::SharedFrame => live(&self.shared_frames, id),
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
            Some(TableId::SharedFrame) => Self::slot(&self.shared_frames, cap.object_ref)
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

    /// REV-01: use-side liveness for a capability -- its `cap_type`
    /// selects the registry table, the slot must hold exactly
    /// `cap.object_gen`, and the cap's own CDT edge must still be valid.
    /// A stale or revoked cap is inert: it resolves NOTHING, never the
    /// recycled occupant of the slot.
    ///
    /// Re-aim (corr-e2e-svc3): the object leg is `cap_names_live_object`,
    /// NOT `slot_matches_handle`. `slot_matches_handle` answers "does this
    /// handle name a live REGISTRY slot" and refuses every non-registry
    /// `CapType` (its `None => false` arm) — correct for its explicit-typed
    /// callers (CNode/Untyped/Frame/DmaDomain roots) but wrong here:
    /// `cap_usable` is consulted on ANY cap (F-EXPIRQ-REV-2's reap tests
    /// the minted `Interrupt` IrqHandler, whose "object" is the packed
    /// line singleton — no registry slot exists to match). For every
    /// non-registry type the canonical verdict is `object_gen == GEN_NONE`,
    /// which `cap_names_live_object` already encodes — the same predicate
    /// `lookup_slot_cap_coords`'s live-object arm uses. For registry types
    /// the two predicates are arm-identical, so this changes nothing for
    /// the family that was never misjudged.
    pub(crate) fn cap_usable(&self, cap: &Capability) -> bool {
        self.cap_names_live_object(cap) && Self::cap_edge_valid(cap)
    }

    fn insert_cap_slot(
        &mut self,
        cnode_id: u64,
        slot: usize,
        mut cap: Capability,
    ) -> Result<(), &'static str> {
        // R-19-1: a registry-backed cap naming a *live* object must carry
        // that object's current generation -- a tripwire for insert paths
        // that forget the stamp. A cap naming an empty slot is inert (it
        // resolves to nothing), so `GEN_NONE` on it is harmless.  Must be
        // computed before borrowing the destination CNode.
        let live_gen = self.registry_live_generation(cap.cap_type, cap.object_ref);

        let Some(cnode) = self.cnode_mut(cnode_id) else {
            return Err("invalid CNode object");
        };

        if slot >= cnode.num_slots() {
            return Err("destination slot out of range");
        }

        if cnode.get(slot).is_some() {
            return Err("destination slot already occupied");
        }

        // F-CL-3: the tripwire covers the empty-slot arm too. The only
        // generation a registry-typed cap may carry is the one the live
        // object reports -- a slot that names a dead or absent object
        // (`live_gen == None`) refuses the install outright, since a
        // corpse cap would occupy the slot while resolving to nothing
        // and block `destination_slot_is_empty` until swept. Non-registry
        // caps carry no registry slot to name; their `GEN_NONE` stamp
        // stays harmless as before.
        if cap.cap_type.registry_table().is_some() && live_gen != Some(cap.object_gen) {
            return Err("registry capability names no live object at the stamped generation");
        }

        // R0.5 policy (`shared/src/r05_vm_policy.rs`): EXECUTE is never a
        // legal right on Vm-family caps -- fail closed at the insert funnel.
        // R0.6 A16-D-4: same rule for `DmaDomain`.
        // A-D1-1: same rule for `SharedFrame` -- a delegated GPA window
        // carries no executable object.
        if (cap.cap_type.is_vm_family()
            || cap.cap_type.is_dma_domain()
            || cap.cap_type.is_shared_frame())
            && cap.has_right(CapRights::EXECUTE)
        {
            return Err("EXECUTE is never legal on Vm-family, DmaDomain, or SharedFrame capabilities");
        }

        // R0.8 §6 (R0_E1 §4 row 18): an `Authority` cap's rights are fixed
        // `R|W` at issuance -- `GRANT`/`REVOKE`/`EXECUTE` can never be
        // legal on one. Fail closed at the funnel: a wider stamp is a
        // kernel bug or a forged cap, never a delegation the contract
        // permits (non-delegable is also enforced per-channel below).
        if cap.cap_type == CapType::Authority && !CapRights::RW.contains(cap.rights) {
            return Err("Authority capability rights exceed the fixed R|W mask");
        }

        // F-CS-2: roll the freshly-minted root edge back on a refused
        // install -- an insert error must never strand an allocated,
        // unreferenced CDT node. Both Err arms here are unreachable
        // behind the slot-range and occupancy pre-checks above (this is
        // defense-in-depth, per the audit): a cap that arrived already
        // stamped keeps its edge, only a node minted in this call is
        // rolled back.
        let minted_edge = cap.cdt_node == CDT_NODE_NONE;
        Self::ensure_root_cdt_node(&mut cap)?;
        let edge = cap.cdt_node;
        let replaced = match cnode.insert(slot, cap) {
            Ok(replaced) => replaced,
            Err(err) => {
                if minted_edge {
                    CDT.lock().revoke(edge);
                }
                return Err(err);
            }
        };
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

    /// F-20-2: generation-gated cptr walk -- the root handle is
    /// revalidated inside the `CAP_SPACE` hold before any CNode walk, so
    /// a revoke+recycle between the caller's TCB read and the lock
    /// acquisition can never walk a recycled occupant (IPC fastpaths).
    pub(crate) fn lookup_slot_cap_gated(
        &self,
        root_cnode: ObjectHandle,
        cptr: u64,
    ) -> Option<Capability> {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return None;
        }
        self.lookup_slot_cap(root_cnode.id, cptr)
    }

    pub(crate) fn lookup_slot_cap(&self, root_cnode_id: u64, cptr: u64) -> Option<Capability> {
        self.lookup_slot_cap_coords(root_cnode_id, cptr, true)
            .map(|(_, _, cap)| cap)
    }

    /// `lookup_slot_cap` plus the containing `(cnode_id, slot)` of the
    /// terminal cap -- MOVE/REVOKE need the coordinates the plain walk
    /// discards (F-CL-4: full cptr paths resolve through here so caps
    /// parked in child CNodes are reachable by every verb). When
    /// `require_live_object` is clear the terminal cap is returned even
    /// if it names a dead/absent object -- REVOKE uses that arm since
    /// revocation exists precisely to kill a live edge, whatever the
    /// object it still names; the edge-liveness gate always applies.
    fn lookup_slot_cap_coords(
        &self,
        root_cnode_id: u64,
        cptr: u64,
        require_live_object: bool,
    ) -> Option<(u64, usize, Capability)> {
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
            // F-CL-4: the live-object arm is gated by the caller -- REVOKE
            // resolves a cap on its edge alone (revoking a live edge is the
            // cleanup path for a cap naming a dead object).
            let dead_cap = !Self::cap_edge_valid(&cap)
                || (require_live_object && !self.cap_names_live_object(&cap));
            if dead_cap {
                return None;
            }
            if !Self::cptr_has_remaining_bits(cptr, bit_offset) {
                return Some((cnode_id, slot, cap));
            }
            // F-CNODE-1-12: leftover cptr bits only ever descend through a
            // CNode -- against any other terminal they were silently
            // truncated and the inner cap resolved anyway.
            if cap.cap_type != CapType::CNode {
                return None;
            }

            cnode_id = cap.object_ref;
        }
        crate::serial_println!("[DEBUG] lookup_slot_cap: MAX_CSPACE_WALK_DEPTH exceeded");
        None
    }

    /// Resolve sender CPtrs for IPC without mutating CSpace or CDT state.
    /// REV-01: `root` is the retained sender root `Capability` -- the walk
    /// begins only for the exact live instance (generation + edge).
    pub(crate) fn resolve_ipc_send_caps(
        &self,
        root: &Capability,
        cptrs: &[u64],
    ) -> Result<[Option<Capability>; 3], &'static str> {
        if cptrs.len() > 3 {
            return Err("too many extra caps (max 3)");
        }
        if !self.cap_usable(root) {
            return Err("sender CSpace root is dead or recycled");
        }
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

    pub(crate) fn validate_retype_request(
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
                // G8: 4 KiB or 2 MiB -- the grant's hugepage
                // granularity. A-D1-5: 1 GiB joins the alphabet -- the
                // gigantic-granule backing a `SHAREDFRAME_MAP_1G`
                // install requires.
                if object_size_bits != FRAME_OBJECT_SIZE_BITS_4K
                    && object_size_bits != crate::syscall::FRAME_OBJECT_SIZE_BITS_2M
                    && object_size_bits != crate::syscall::FRAME_OBJECT_SIZE_BITS_1G
                {
                    return Err("Frame retype expects size_bits 12, 21 or 30");
                }
                Ok(())
            }
            CapType::IoMem => {
                if count != 1 {
                    return Err("IoMem retype supports count=1 only");
                }
                // A-38-1: IoMem objects carry leaf-granule sizes --
                // 4 KiB / 2 MiB / 1 GiB -- the same set the claim's
                // chunk enumeration mints.
                if !veridian_shared::ddenv::IOMEM_CHUNK_SIZE_BITS.contains(&object_size_bits) {
                    return Err("IoMem retype expects size_bits in {12,21,30}");
                }
                Ok(())
            }
            // Orch4 step 2: a sub-Untyped (per-band arena the pm recycles).
            // 4 KiB..=4 MiB; its range stays inside the parent's carve.
            CapType::Untyped => {
                if count != 1 {
                    return Err("Untyped retype supports count=1 only");
                }
                if !(12..=22).contains(&object_size_bits) {
                    return Err("Untyped retype expects size_bits in [12..22]");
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
        let root_cnode = CNode::new(ROOT_CNODE_RADIX_BITS, 0, 0)
            .ok_or("failed to create root CNode (slots pool full)")?;
        let root_handle = self.alloc_cnode(root_cnode)?;
        // R0.8 §2.4: record the creation profile under the exact
        // registry handle -- the `SYS_DEVICE_CLAIM` caller gate reads it.
        // A failure must not mint an unprofiled root (SystemManager
        // would then be uncapable of its own provisioning verb): free
        // the just-allocated slot -- never roll back the generation.
        if let Err(err) = self.register_root_profile(root_handle, profile) {
            self.cnodes[(root_handle.id - 1) as usize].object = None;
            return Err(err);
        }
        let root_cnode_id = root_handle.id;
        let root_cap = Capability::for_object(CapType::CNode, CapRights::ALL, root_handle);

        // F-SD-5 (corr-w25-space-doors): the bootstrap chain commits
        // all-or-nothing. Every `?` leg used to bail mid-sequence,
        // leaving earlier installed caps, minted registry objects, and
        // PMM blocks unreferenced under a dead root. The chain now
        // records what it commits -- `armed` holds every slot already
        // carrying a cap, `owned` every minted untyped (its PMM block,
        // order, and registry id) -- and `rollback_bootstrap_chain`
        // unwinds the lot before any Err returns, leaving zero
        // observable partial state (the register_root_profile refuse
        // idiom above, verbatim).
        let mut armed: heapless::Vec<usize, 80> = heapless::Vec::new();
        let mut owned: heapless::Vec<(crate::mm::address::PhysAddr, usize, u64), 80> =
            heapless::Vec::new();

        if let Err(err) = self.insert_cap_slot(root_cnode_id, ROOT_SELF_SLOT, root_cap.clone()) {
            self.rollback_bootstrap_chain(root_cnode_id, &armed, &owned);
            return Err(err);
        }
        let _ = armed.push(ROOT_SELF_SLOT);

        let ut_base = match crate::mm::pmm::PMM
            .lock()
            .allocate(BOOTSTRAP_UNTYPED_ORDER)
        {
            Some(base) => base,
            None => {
                self.rollback_bootstrap_chain(root_cnode_id, &armed, &owned);
                return Err("failed to allocate bootstrap untyped memory");
            }
        };
        let ut_size_bits = (12 + BOOTSTRAP_UNTYPED_ORDER) as u8;
        let ut_handle = match self.alloc_untyped(UntypedMemory::new_owned(
            ut_base,
            ut_size_bits,
            BOOTSTRAP_UNTYPED_ORDER as u8,
        )) {
            Ok(handle) => handle,
            Err(err) => {
                let _ = crate::mm::pmm::PMM.lock().free(ut_base, BOOTSTRAP_UNTYPED_ORDER);
                self.rollback_bootstrap_chain(root_cnode_id, &armed, &owned);
                return Err(err);
            }
        };
        let _ = owned.push((ut_base, BOOTSTRAP_UNTYPED_ORDER, ut_handle.id));
        let ut_cap = Capability::for_object(CapType::Untyped, CapRights::ALL, ut_handle);
        if let Err(err) = self.insert_cap_slot(root_cnode_id, ROOT_UNTYPED_SLOT, ut_cap) {
            self.rollback_bootstrap_chain(root_cnode_id, &armed, &owned);
            return Err(err);
        }
        let _ = armed.push(ROOT_UNTYPED_SLOT);

        // ADR-0005: Minimal roots stop here -- authority beyond the self
        // CNode and one bootstrap Untyped must arrive by explicit grant.
        if profile == RootCspaceProfile::Minimal {
            return Ok(root_cap);
        }

        // Dedicated RAM Untyped for transient frame-heavy validation paths.
        // This keeps the generic bootstrap Untyped available for endpoints,
        // CNodes, TCBs, and loader-owned objects without requiring a PMM block
        // larger than the current 4 MiB buddy maximum.
        let frame_ut_base = match crate::mm::pmm::PMM
            .lock()
            .allocate(FRAME_UNTYPED_ORDER)
        {
            Some(base) => base,
            None => {
                self.rollback_bootstrap_chain(root_cnode_id, &armed, &owned);
                return Err("failed to allocate frame untyped memory");
            }
        };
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
                self.rollback_bootstrap_chain(root_cnode_id, &armed, &owned);
                return Err(err);
            }
        };
        let _ = owned.push((frame_ut_base, FRAME_UNTYPED_ORDER, frame_ut_handle.id));
        let frame_ut_cap =
            Capability::for_object(CapType::Untyped, CapRights::ALL, frame_ut_handle);
        if let Err(err) =
            self.insert_cap_slot(root_cnode_id, ROOT_FRAME_UNTYPED_SLOT, frame_ut_cap)
        {
            self.rollback_bootstrap_chain(root_cnode_id, &armed, &owned);
            return Err(err);
        }
        let _ = armed.push(ROOT_FRAME_UNTYPED_SLOT);

        // ADR-0005 memory-grant pool: buddy-safe 4 MiB untypeds the
        // loader uses to pre-provision child heaps, worker stacks, and
        // domain grant bands, so children never need the uncapped
        // anon-mapping concession. The carve is probe-and-stop: a host
        // whose order-10 buddy room runs short keeps the slots it
        // carved and reports the partial fill -- every pool consumer
        // already fails closed on an empty slot (the grant-band copy
        // and the provisioning cursor draws), so a shortfall is the
        // named staging bound, never a boot panic.
        let mut carved = 0usize;
        for &slot in veridian_shared::syscall_abi::AGENT_MEM_UNTYPED_SLOTS.iter() {
            let Some(base) = crate::mm::pmm::PMM.lock().allocate(FRAME_UNTYPED_ORDER) else {
                crate::serial_println!(
                    "[CAP] agent-mem pool carve stopped: {carved}/{} slots filled",
                    veridian_shared::syscall_abi::AGENT_MEM_UNTYPED_SLOTS.len()
                );
                break;
            };
            let handle = match self.alloc_untyped(UntypedMemory::new_owned(
                base,
                frame_ut_size_bits,
                FRAME_UNTYPED_ORDER as u8,
            )) {
                Ok(handle) => handle,
                Err(err) => {
                    let _ = crate::mm::pmm::PMM.lock().free(base, FRAME_UNTYPED_ORDER);
                    self.rollback_bootstrap_chain(root_cnode_id, &armed, &owned);
                    return Err(err);
                }
            };
            let _ = owned.push((base, FRAME_UNTYPED_ORDER, handle.id));
            let cap = Capability::for_object(CapType::Untyped, CapRights::ALL, handle);
            if let Err(err) = self.insert_cap_slot(root_cnode_id, slot as usize, cap) {
                self.rollback_bootstrap_chain(root_cnode_id, &armed, &owned);
                return Err(err);
            }
            let _ = armed.push(slot as usize);
            carved += 1;
        }

        // Insert global IoPort capability (allows ports 0..65535)
        let ioport_cap = Capability::new(CapType::IoPort, CapRights::ALL, 0xFFFF0000u64);
        if let Err(err) = self.insert_cap_slot(root_cnode_id, ROOT_IOPORT_SLOT, ioport_cap) {
            self.rollback_bootstrap_chain(root_cnode_id, &armed, &owned);
            return Err(err);
        }
        let _ = armed.push(ROOT_IOPORT_SLOT);

        // Insert global Interrupt capability (allows IRQs 0..255)
        let interrupt_cap = Capability::new(CapType::Interrupt, CapRights::ALL, 0xFF0000u64);
        if let Err(err) =
            self.insert_cap_slot(root_cnode_id, ROOT_INTERRUPT_SLOT, interrupt_cap)
        {
            self.rollback_bootstrap_chain(root_cnode_id, &armed, &owned);
            return Err(err);
        }
        let _ = armed.push(ROOT_INTERRUPT_SLOT);

        // Insert global Policy manager capability
        let policy_cap = Capability::new(CapType::Policy, CapRights::ALL, 0);
        if let Err(err) = self.insert_cap_slot(root_cnode_id, ROOT_POLICY_SLOT, policy_cap) {
            self.rollback_bootstrap_chain(root_cnode_id, &armed, &owned);
            return Err(err);
        }
        let _ = armed.push(ROOT_POLICY_SLOT);

        // Expose a Reserved/MMIO physical region as Untyped at slot 20
        let mut found_reserved = false;
        // SEC-02: the reserved-page *declaration* and this slot-20 *carve*
        // must name the same physical page, or the §1.3 declared-window
        // ownership gate in `retype_into_slot` has nothing to match.
        // They used to be derived independently -- the record from
        // `hints.reserved_page` (first non-Usable memory-map region,
        // main.rs:1444) and this carve from the first *eligible*
        // Reserved/MMIO region (F-UR-6) -- so on the integrated baseline
        // the record described a page nobody retypes while the retypeable
        // page (0x800000) was declared by nobody: an unowned caller could
        // retype it to IoMem with no ownership check at all.
        //
        // The carve now follows the declaration. When a reserved-page
        // record is authored, only that base is eligible, so the gate
        // always covers the window Ring 3 can retype. If the declared
        // base is not an eligible region, nothing is carved rather than
        // exposing a window no record covers (fail-closed).
        #[cfg(feature = "r02b-i1-logical-topology")]
        let declared_window = claim_inventory_tree().and_then(|tree| {
            let id = crate::platform::device_tree::DeviceId::platform(
                crate::platform::device_tree::DECLARED_DEVICE_NAMESPACE,
                reserved_window::RESERVED_PAGE_DEVICE_ID,
            );
            tree.devices()
                .find(|device| device.id() == id)
                .and_then(|device| {
                    device
                        .resources()
                        .mmio_windows()
                        .next()
                        .map(|window| reserved_window::ReservedWindow {
                            base: window.phys(),
                            len: window.len(),
                        })
                })
        });
        // No inventory profile: nothing is declared, so the eligibility
        // scan decides alone (unchanged behaviour for the default
        // kernel profile).
        #[cfg(not(feature = "r02b-i1-logical-topology"))]
        let declared_window: Option<reserved_window::ReservedWindow> = None;
        // SAFETY: the static is written once during init before concurrent readers run.
        let boot_info = unsafe { crate::BOOT_INFO };
        // F-UR-4 (w25-fix-untyped-retype): the framebuffer range slot 21
        // describes is computed before the slot-20 scan so a candidate
        // that covers it (or a kernel-owned MMIO window, F-UR-6) is
        // skipped -- two independent watermarks must never carve the
        // same phys page.
        let fb_range = boot_info
            .and_then(|info| info.framebuffer)
            .and_then(|fb| fb.address.checked_add(fb.size).map(|end| (fb.address, end)));
        if let Some(info) = boot_info {
            let regions = info.memory_map.regions();
            // SEC-02: classify every region once, decide once, through
            // the single definition both this carve and the retype
            // ownership gate consume. The declaration and the carve used
            // to be derived independently and diverged, which left the
            // page Ring 3 can retype (`0x800000`) declared by nobody --
            // the gate then had nothing to match and an unowned caller
            // minted an IoMem cap over real MMIO.
            // Takes plain fields, not a `&MemoryRegion`: the kernel's
            // `regions()` is a slice while the host harness's is a vec, and
            // both must compile this same decision without a type dance.
            let classify = |base: u64, len: u64, usable: bool| {
                use crate::platform::reserved_window::Candidate;
                let size_bits = 12u8; // 4 KiB
                if usable {
                    return Candidate {
                        base,
                        len,
                        blocked: true,
                    };
                }
                // F-UR-4 + F-UR-6 (w25-fix-untyped-retype): the page must
                // lie whole inside its declared descriptor and overlap
                // none of: a kernel-owned MMIO window (IOAPIC/LAPIC plus
                // the dynamic DMAR DRHD / HPET / MCFG ECAM windows the
                // kernel programs at firmware-reported bases --
                // F-UR-REV-1, corr-w25-untyped-rev), a bootloader-reserved
                // range, or the framebuffer range slot 21 describes.
                let blocked = match MmioWindow::new(base, 1u64 << size_bits) {
                    Ok(candidate) => {
                        let cand_end = base + (1u64 << size_bits);
                        // The host BootInfo carries only memory_map +
                        // framebuffer; the bootloader-reserved leg is
                        // bare-metal-only there.
                        #[cfg(target_os = "none")]
                        let reserved_blocked = info
                            .reserved_ranges
                            .iter()
                            .take(info.reserved_count as usize)
                            .any(|&(rs, re)| base < re && rs < cand_end);
                        #[cfg(not(target_os = "none"))]
                        let reserved_blocked = false;
                        KERNEL_OWNED_MMIO.iter().any(|&(kbase, klen)| {
                            MmioWindow::new(kbase, klen)
                                .map_or(false, |kwin| kwin.overlaps(candidate))
                        }) || kernel_programmed_mmio_overlaps(candidate)
                            || reserved_blocked
                            || fb_range.map_or(false, |(fs, fe)| base < fe && fs < cand_end)
                    }
                    Err(_) => true, // an inexpressible window can never retype
                };
                Candidate {
                    base,
                    len,
                    blocked,
                }
            };
            let object_size = 1u64 << 12;
            let mut decision = reserved_window::decide_reserved_window(
                declared_window,
                regions.iter().map(|region| {
                    classify(
                        region.start,
                        region.size,
                        region.kind
                            == veridian_shared::boot_info::MemoryRegionKind::Usable,
                    )
                }),
                object_size,
            );
            if decision
                == CarveDecision::Nothing(NothingReason::DeclaredBaseNotEligible)
            {
                // The declaration names a page the eligibility scan
                // rejects. Never carve a different page silently -- that
                // is precisely how the declaration stopped covering the
                // retypeable page. Keep the slot-20 untyped this boot
                // depends on by re-deciding without the declaration, and
                // say so, so the wiring gets repaired rather than
                // trusted.
                crate::serial_println!(
                    "[CAP] SEC-02: declared reserved page {:#x} is not an eligible Reserved/MMIO region -- re-anchoring the carve to the eligible page",
                    declared_window.map_or(0, |window| window.base)
                );
                decision = reserved_window::decide_reserved_window(
                    None,
                    regions.iter().map(|region| {
                    classify(
                        region.start,
                        region.size,
                        region.kind
                            == veridian_shared::boot_info::MemoryRegionKind::Usable,
                    )
                }),
                    object_size,
                );
            }
            if let Some(window) = decision.window() {
                // Publish the decision: the retype ownership gate
                // consumes this instead of re-deriving the window from
                // the inventory record.
                // Publish through the shared set; a full set is a carve
                // failure, never a silently ungated window.
                let published = reserved_window::publish(
                    &mut *CARVED_WINDOWS.lock(),
                    reserved_window::PublishedWindow {
                        window,
                        device_id: reserved_window::RESERVED_PAGE_DEVICE_ID,
                        policy: reserved_window::GatePolicy::RequireOwnership,
                    },
                );
                if !published {
                    crate::serial_println!(
                        "[CAP] SEC-02: published-window set full -- refusing the slot-20 carve"
                    );
                    return Err("published-window set full");
                }
                // SEC-02 image-versioned presence marker: printed when the
                // gate is ARMED (a window exists to refuse), before the
                // UART claim, so a boot log proves the image carries the
                // gate and names the window it covers. The matching refusal
                // token is `GATE_REFUSAL`, emitted on the SYS_RETYPE line.
                crate::serial_println!(
                    "[CAP] refusal-gate F-L7-SEC02-1 armed window={:#x} len={:#x}",
                    window.base,
                    window.len
                );
                let base = window.base;
                let size_bits = 12u8; // 4 KiB
                if let Ok(ut_handle) = self.alloc_untyped(UntypedMemory::new_foreign(
                    crate::mm::address::PhysAddr::new(base),
                    size_bits,
                )) {
                    let ut_cap =
                        Capability::for_object(CapType::Untyped, CapRights::ALL, ut_handle);
                    if self
                        .insert_cap_slot(
                            root_cnode_id,
                            veridian_shared::slot_layout::BOOTSTRAP_ROOT_MMIO_RESERVED_SLOT as usize,
                            ut_cap,
                        )
                        .is_ok()
                    {
                        crate::serial_println!(
                            "[CAP] Created MMIO/Reserved Untyped at slot 20 for phys {0:#x}",
                            base
                        );
                        found_reserved = true;
                    }
                }
            }
        }
        if !found_reserved {
            // F-UR-6 (w25-fix-untyped-retype): no fixed fallback -- the
            // old 0xFEC00000 arm pinned the IOAPIC page verbatim and
            // handed the SystemManager root a retypeable cap over
            // kernel-local MMIO. An absent slot-20 fails closed: mint
            // copies tolerate the empty slot and the declared-device
            // claim path is unaffected.
            crate::serial_println!(
                "[CAP] No eligible Reserved/MMIO region for slot 20 (kernel-owned/fb/reserved overlap or none mapped)"
            );
        }

        // Expose the UEFI Framebuffer as Untyped at slot 21
        if let Some(info) = boot_info {
            if let Some(fb_info) = info.framebuffer {
                // SEC-02 follow-up: ONE derivation for the carve, the
                // inventory hint and the Display record
                // (`reserved_window::derive_framebuffer_window`). This site
                // used the RAW `fb.address` with `checked_ilog2`, while the
                // record used an aligned-down base and a hardcoded 0x1000 --
                // so the published window and the declared window disagreed
                // in both base and length. F-CNODE-1-4 (floor length: never
                // cover more than the real device) is preserved inside the
                // derivation, and `checked_ilog2`'s zero-sized drop with it.
                if let Some(derivation) =
                    reserved_window::derive_framebuffer_window(fb_info.address, fb_info.size)
                {
                    let base = derivation.window.base;
                    let size_bits = derivation.size_bits;
                    if let Ok(ut_handle) = self.alloc_untyped(UntypedMemory::new_foreign(
                        crate::mm::address::PhysAddr::new(base),
                        size_bits,
                    )) {
                        let ut_cap =
                            Capability::for_object(CapType::Untyped, CapRights::ALL, ut_handle);
                        if self.insert_cap_slot(root_cnode_id, 21, ut_cap).is_ok() {
                            // SEC-02 defence-in-depth: every carve states its
                            // gate policy. The display window is EXEMPT by
                            // necessity, not oversight: the console server
                            // retypes this untyped to IoMem page-by-page for
                            // the whole framebuffer
                            // (bootcheck/src/payload_console.rs:304-306, 1000
                            // pages) and spins on refusal, and no domain claims
                            // the Display record. Gating it would break the
                            // console, so the exposure is RECORDED here rather
                            // than silently inherited -- removing it needs the
                            // console to claim the record first.
                            let _ = reserved_window::publish(
                                &mut *CARVED_WINDOWS.lock(),
                                reserved_window::PublishedWindow {
                                    window: derivation.window,
                                    device_id: reserved_window::FRAMEBUFFER_DEVICE_ID,
                                    policy: reserved_window::GatePolicy::Exempt(
                                        "console display path retypes this untyped; gating it breaks the console",
                                    ),
                                },
                            );
                            crate::serial_println!(
                                "[CAP] Created Framebuffer Untyped at slot 21 for phys {0:#x} (size_bits={1})",
                                base,
                                size_bits
                            );
                        }
                    }
                }
            }
        }

        Ok(root_cap)
    }

    /// F-SD-5 helper (corr-w25-space-doors): unwind
    /// `create_root_cspace`'s bootstrap chain after a mid-sequence
    /// refuse. `armed` names every slot already carrying a cap --
    /// revoked in reverse so the CDT edge goes with the cap; `owned`
    /// names every minted untyped -- its registry slot clears and its
    /// PMM block returns to the buddy (generations stay burned, never
    /// rolled back); the root CNode slot itself clears last. The
    /// caller's `armed`/`owned` vecs are consulted by shared
    /// reference -- nothing the unwind frees can out-reference what
    /// stays.
    fn rollback_bootstrap_chain(
        &mut self,
        root_cnode_id: u64,
        armed: &[usize],
        owned: &[(crate::mm::address::PhysAddr, usize, u64)],
    ) {
        for &slot in armed.iter().rev() {
            let _ = self.revoke_cap_in_slot(root_cnode_id, slot as u64);
        }
        for &(base, order, ut_id) in owned.iter() {
            self.untypeds[(ut_id - 1) as usize].object = None;
            if let Err(err) = crate::mm::pmm::PMM.lock().free(base, order) {
                crate::serial_println!(
                    "[CAP] bootstrap rollback residue: pmm free {err:?} at {:#x}",
                    base.as_u64()
                );
            }
        }
        self.cnodes[(root_cnode_id - 1) as usize].object = None;
    }

    /// F-20-2: the root and source arguments are generation-exact
    /// `ObjectHandle`s and are re-validated against the live registry at the
    /// top of the `CAP_SPACE` hold -- a root CNode or source Untyped revoked
    /// and recycled between the caller's resolution and this call cannot be
    /// walked or consumed.
    /// `source_edge` is the carving untyped *capability's* CDT edge
    /// `(cdt_node, cdt_gen)` -- F-CNODE-1-1: products of a retype are
    /// DERIVED under that edge, so revoking the untyped cap cascades to
    /// every object carved from it. `(CDT_NODE_NONE, GEN_NONE)` marks an
    /// edge-less source cap (bootstrap/test): products keep the root mint.
    pub(crate) fn retype_into_slot(
        &mut self,
        root_cnode: ObjectHandle,
        source_untyped: ObjectHandle,
        source_rights: CapRights,
        dest_cptr: u64,
        object_type: CapType,
        object_size_bits: u8,
        count: usize,
        source_edge: (u32, u32),
    ) -> Result<Capability, &'static str> {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err("CSpace root is dead or recycled");
        }
        if !self.slot_matches_handle(CapType::Untyped, source_untyped) {
            return Err("source Untyped is dead or recycled");
        }
        let root_cnode_id = root_cnode.id;
        let source_untyped_id = source_untyped.id;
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

        // Orch4 hardening: a sub-Untyped (parent is itself an Untyped) may
        // not be retyped into another Untyped -- nesting depth stays 1.
        // Fail-closed, before any allocation or watermark movement.
        if object_type == CapType::Untyped
            && matches!(
                self.untypeds[(source_untyped_id - 1) as usize].parent,
                ParentRef::Untyped { .. }
            )
        {
            return Err("nested Untyped retype refused");
        }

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
        // F-24.8a-1 (§1.3): the declared devices a retype IoMem window
        // covers, each with the caller's live claim generation -- the set
        // the installed cap is bound to below. Empty for every non-IoMem
        // type and for undeclared/overlap-free windows.
        let mut covered: heapless::Vec<(DeviceId, u32), MAX_RETYPE_COVERED_DEVICES> =
            heapless::Vec::new();
        if object_type == CapType::IoMem {
            if in_usable {
                return Err("Usable RAM cannot be retyped to IoMem");
            }
            // R0.8 §1.3 (row 3): retyping over a *declared* device MMIO
            // window is a device-resource creation -- the caller's root
            // must own the device under the live claim generation, else
            // fail-closed. Undeclared foreign ranges carry no device
            // authority and stay retype-legal (INV-DD-12). The check runs
            // before the untyped's watermark moves -- nothing is consumed
            // on rejection.
            // SEC-02: one identity for both gate legs -- the record
            // walk below and the carve's published window.
            let caller_packed = pack_owner_root(root_cnode.id, root_cnode.generation);
            if let Some(tree) = claim_inventory_tree() {
                let retype_window = MmioWindow::new(target_phys, total_size)
                    .map_err(|_| "invalid retype window")?;
                for device in tree.devices() {
                    if !device
                        .resources()
                        .mmio_windows()
                        .any(|window| window.overlaps(retype_window))
                    {
                        continue;
                    }
                    match ownership::owner_of(&device.id()) {
                        Some((claim_gen, owner)) if owner == caller_packed => {
                            if covered.push((device.id(), claim_gen)).is_err() {
                                return Err(
                                    "IoMem retype window covers too many declared devices"
                                );
                            }
                        }
                        _ => {
                            return Err(
                                reserved_window::GATE_REFUSAL
                            );
                        }
                    }
                }
            }
            // SEC-02: the gate also consumes the carve's own published
            // decision, so the window Ring 3 can actually retype is
            // covered even when the inventory record is missing or
            // anchored on some other page. This leg is refusal-only: it
            // never adds a binding (the record leg above owns that), so
            // it cannot duplicate a `covered` entry.
            // Keyed off the CARVE DECISION, never off a slot number: any
            // window a carve published with `RequireOwnership` that this
            // retype lands inside needs the owning claim. A window a future
            // carve installs is covered the moment it publishes, and a carve
            // that means to stay ungated must say so (`GatePolicy::Exempt`).
            if let Some(entry) = gated_carved_window(target_phys, total_size) {
                let device = crate::platform::device_tree::DeviceId::platform(
                    crate::platform::device_tree::DECLARED_DEVICE_NAMESPACE,
                    entry.device_id,
                );
                match ownership::owner_of(&device) {
                    Some((_claim_gen, owner)) if owner == caller_packed => {}
                    _ => return Err(reserved_window::GATE_REFUSAL),
                }
            }
            // §2.3-shaped preflight: the covered set binds one record per
            // device -- a capacity failure must reject before the untyped
            // is consumed, not strand a half-bound cap.
            if covered.len() > ownership::claim_capacity_free().1 {
                return Err("device binding capacity exhausted");
            }
        } else {
            if !in_usable {
                // F-UR-3 (w25-fix-untyped-retype): refusal text restored
                // to the arm it guards -- the IoMem arm is the only path
                // that may retype outside usable RAM.
                return Err("Non-RAM/Reserved memory can only be retyped to IoMem");
            }
        }

        // R-19-2: record the exact parentage (untyped index + slot
        // generation) -- hoisted ahead of the carve so the F-UR-2 quota
        // below can count this untyped's live children before the
        // watermark moves.
        let source_gen = self.untypeds[(source_untyped_id - 1) as usize].generation;
        let parent_ref = ParentRef::Untyped {
            index: source_untyped_id as u16,
            generation: source_gen,
        };

        // F-UR-2 (w25-fix-untyped-retype): registry objects land in the
        // single global CAP_SPACE tables while the per-domain bound is
        // untyped BYTES -- and the carved bytes are phantom (registry
        // objects never occupy them), so ~16 KiB of budget can fill the
        // 256-entry endpoint table: a cross-domain object-creation DoS.
        // The seL4 contract says the untyped IS the quota; make it the
        // quota for the scarce resource the carve actually consumes:
        // each untyped mints at most a quarter of each registry table,
        // so one untyped can never fill a table and a domain's registry
        // footprint stays bounded by the untypeds it was granted.
        // F-UR-REV-2 (corr-w25-untyped-rev): the phys-bearing types
        // (Frame/IoMem) mint registry objects too -- both arms stamp
        // `self.frames`, the shared 12,288-entry table -- so they count
        // live children against the frames-table quarter bound exactly
        // like the 256-entry tables. The byte bound still applies on
        // top; the registry slot, not the carved range, was the scarce
        // resource the audit named.
        let live_children = match object_type {
            CapType::Endpoint => self
                .endpoints
                .iter()
                .filter(|slot| slot.has_parent(parent_ref))
                .count(),
            CapType::Notification => self
                .notifications
                .iter()
                .filter(|slot| slot.has_parent(parent_ref))
                .count(),
            CapType::CNode => self
                .cnodes
                .iter()
                .filter(|slot| slot.has_parent(parent_ref))
                .count(),
            CapType::Tcb => self
                .tcbs
                .iter()
                .filter(|slot| slot.has_parent(parent_ref))
                .count(),
            // Frame and IoMem products share the single frames
            // registry -- one arm covers both so a mixed parent
            // cannot split its footprint across two budgets.
            CapType::Frame | CapType::IoMem => self
                .frames
                .iter()
                .filter(|slot| slot.has_parent(parent_ref))
                .count(),
            CapType::Untyped => self
                .untypeds
                .iter()
                .filter(|slot| slot.has_parent(parent_ref))
                .count(),
            _ => 0,
        };
        let registry_quota = match object_type {
            CapType::Endpoint => MAX_REGISTRY_ENDPOINTS / 4,
            CapType::Notification => MAX_REGISTRY_NOTIFICATIONS / 4,
            CapType::CNode => MAX_REGISTRY_CNODES / 4,
            CapType::Tcb => MAX_REGISTRY_TCBS / 4,
            CapType::Frame | CapType::IoMem => MAX_REGISTRY_FRAMES / 4,
            CapType::Untyped => MAX_REGISTRY_UNTYPEDS / 4,
            _ => usize::MAX,
        };
        if live_children.saturating_add(count as usize) > registry_quota {
            return Err("untyped registry-object quota exhausted");
        }

        let pre_watermark;
        let retyped = {
            let Some(untyped) = self.untyped_mut(source_untyped_id) else {
                crate::serial_println!("[CAP] retype_into_slot: invalid Untyped object");
                return Err("invalid Untyped object");
            };
            // F-CNODE-1-3: capture the pre-carve watermark -- every fallible
            // arm below routes through `abort_retype`, which restores it so
            // a refused retype burns no pool.
            pre_watermark = untyped.watermark;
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

        // F-UR-1 (w25-fix-untyped-retype): a Frame cap hands its carved
        // phys to the holder verbatim -- every consumer (SYS_FRAME_MAP,
        // the DMA and gmem install legs) maps the raw range, so the
        // F-22-13 hazard class (PMM-recycled contents leaking across
        // domains) lives at the carve, not at any one door. Scrub the
        // range once here -- the seL4 retype-clear model -- covering all
        // consumers at a single point. Only Frame is a phys-bearing RAM
        // type: IoMem carves device ranges that must never be written,
        // and the registry-only types expose no phys to the cap holder.
        // Bare-metal only: on host the direct map does not exist.
        // F-UR-REV-4 (corr-w25-untyped-rev): the scrub's under-CAP_SPACE
        // extent is the carve extent -- up to 1 GiB at
        // `object_size_bits == 30` -- so one maximally-sized retype
        // stalls every capability-space operation for the memset.
        // Chunk the scrub into FRAME_SCRUB_CHUNK_BYTES bursts so no
        // single write runs unbounded. Residual, honestly disclosed in
        // docs/tracku/FIX_W25_UNTYPED_RETYPE.md: the whole scrub still
        // completes inside the same CAP_SPACE hold -- splitting the
        // carve/mint critical section to drop the lock would re-open
        // the untyped to concurrent revoke/retype between halves, so
        // the bound is accounted, not eliminated.
        #[cfg(target_os = "none")]
        if object_type == CapType::Frame {
            let frame_ptr = retyped
                .phys_base
                .as_u64()
                .checked_add(crate::mm::address::DIRECT_MAP_OFFSET)
                .expect("phys + direct-map offset overflows") as *mut u8;
            // SAFETY: `frame_ptr` names the just-carved untyped window --
            // usable RAM is direct-map resident and `total_size` was
            // bound-checked against the untyped's own extent above.
            // Each chunk re-derives its extent from the same bounds.
            let mut offset = 0usize;
            while offset < total_size as usize {
                let chunk =
                    core::cmp::min(FRAME_SCRUB_CHUNK_BYTES as usize, total_size as usize - offset);
                unsafe { core::ptr::write_bytes(frame_ptr.add(offset), 0, chunk) };
                offset += chunk;
            }
        }

        // A-19-4 (§3.8): the first cap of a carved object never exceeds the
        // authority of the source Untyped cap -- READ/WRITE/GRANT intersect,
        // REVOKE is always granted, EXECUTE comes from the family mask.
        let created_rights = created_cap_rights(object_type, source_rights);

        let mut new_cap = match self.retype_alloc(
            object_type,
            object_size_bits,
            created_rights,
            parent_ref,
            retyped.phys_base,
            root_cnode,
        ) {
            Ok(cap) => cap,
            Err(err) => {
                return self.abort_retype(source_untyped_id, pre_watermark, None, err);
            }
        };

        // F-CNODE-1-1: the product attaches under the carving untyped
        // cap's own CDT edge -- CNODE_REVOKE on that cap is then total over
        // every object carved from it. An edge-less source keeps the root
        // mint (`insert_cap_slot`'s `ensure_root_cdt_node` stamps it).
        if source_edge.0 != CDT_NODE_NONE {
            let (node, edge_gen) = match Self::derive_cdt_node(source_edge.0, source_edge.1)
            {
                Ok(edge) => edge,
                Err(err) => {
                    return self.abort_retype(
                        source_untyped_id,
                        pre_watermark,
                        Some((object_type, new_cap.object_handle())),
                        err,
                    );
                }
            };
            new_cap.cdt_node = node;
            new_cap.cdt_gen = edge_gen;
        }

        // F-24.8a-1 (§1.3/INV-DD-3/INV-DD-4): a retype cap over covered
        // declared windows is a delivered device-resource cap -- it enters
        // the same `DeviceBindingTable` the claim path uses, one record
        // per covered `(DeviceId, claim_generation)`, so delegation gates
        // confine it to the OwningRoot and revoke cascades kill it.
        // Binding capacity was preflighted before the untyped consumed.
        if !covered.is_empty() {
            // Edge-less sources still mint a root here; a derived edge is
            // already stamped for edge-full sources (no-op).
            if let Err(err) = Self::ensure_root_cdt_node(&mut new_cap) {
                return self.abort_retype(
                    source_untyped_id,
                    pre_watermark,
                    Some((object_type, new_cap.object_handle())),
                    err,
                );
            }
            let (node, edge_gen) = (new_cap.cdt_node, new_cap.cdt_gen);
            if let Err(err) = self.insert_cap_slot(root_cnode_id, dest_slot, new_cap.clone())
            {
                CDT.lock().revoke(node);
                return self.abort_retype(
                    source_untyped_id,
                    pre_watermark,
                    Some((object_type, new_cap.object_handle())),
                    err,
                );
            }
            for &(device, claim_gen) in covered.iter() {
                if ownership::bind_cap(node, edge_gen, device, claim_gen).is_err() {
                    // Unreachable after the preflight -- unwind fully so a
                    // partially-bound cap never stands: slot, bindings,
                    // edge, minted frame object, consumed watermark.
                    let _ = self
                        .cnode_mut(root_cnode_id)
                        .and_then(|cnode| cnode.remove(dest_slot));
                    let _ = ownership::unbind_cap(node, edge_gen);
                    CDT.lock().revoke(node);
                    return self.abort_retype(
                        source_untyped_id,
                        pre_watermark,
                        Some((object_type, new_cap.object_handle())),
                        "device binding failed",
                    );
                }
            }
            return Ok(new_cap);
        }

        if let Err(err) = self.insert_cap_slot(root_cnode_id, dest_slot, new_cap.clone()) {
            // The product edge was derived outside the funnel -- it is the
            // caller's to release on failure, same as the covered arm.
            if new_cap.cdt_node != CDT_NODE_NONE {
                CDT.lock().revoke(new_cap.cdt_node);
            }
            return self.abort_retype(
                source_untyped_id,
                pre_watermark,
                Some((object_type, new_cap.object_handle())),
                err,
            );
        }
        Ok(new_cap)
    }

    /// F-CNODE-1-3: abort a retype whose untyped watermark already moved --
    /// restore the pre-carve watermark so a refused retype burns no pool,
    /// and clear a registry object that was minted but never installed (it
    /// would otherwise sit orphaned until teardown).
    fn abort_retype(
        &mut self,
        source_untyped_id: u64,
        pre_watermark: u64,
        allocated: Option<(CapType, ObjectHandle)>,
        err: &'static str,
    ) -> Result<Capability, &'static str> {
        if let Some((cap_type, handle)) = allocated {
            self.clear_registry_object(cap_type, handle);
        }
        if let Some(untyped) = self.untyped_mut(source_untyped_id) {
            untyped.watermark = pre_watermark;
        }
        Err(err)
    }

    /// Drop a registry object that was allocated but never reached a cap
    /// slot -- `object = None` + `parent = None` mirrors the alloc reset in
    /// `alloc_object`. `has_parent` requires a live object, so clearing
    /// the object also releases the `ParentRef::Untyped` pin atomically.
    fn clear_registry_object(&mut self, cap_type: CapType, handle: ObjectHandle) {
        macro_rules! clear {
            ($table:expr) => {
                if let Some(slot) = $table.get_mut((handle.id - 1) as usize) {
                    if slot.generation == handle.generation {
                        slot.object = None;
                        slot.parent = ParentRef::None;
                    }
                }
            };
        }
        match cap_type {
            CapType::Endpoint => clear!(self.endpoints),
            CapType::Notification => clear!(self.notifications),
            CapType::CNode => clear!(self.cnodes),
            CapType::Tcb => clear!(self.tcbs),
            CapType::Frame | CapType::IoMem => clear!(self.frames),
            CapType::Untyped => clear!(self.untypeds),
            _ => {}
        }
    }

    /// The object-allocating arm of `retype_into_slot`, extracted so its
    /// failures can route through `abort_retype` uniformly. The product
    /// cap leaves unstamped -- the caller attaches the carving untyped's
    /// derivation edge before install (F-CNODE-1-1).
    fn retype_alloc(
        &mut self,
        object_type: CapType,
        object_size_bits: u8,
        created_rights: CapRights,
        parent_ref: ParentRef,
        phys_base: PhysAddr,
        root_cnode: ObjectHandle,
    ) -> Result<Capability, &'static str> {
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
                    _phys_base: phys_base,
                    _size_bits: object_size_bits,
                    priority: 128,
                    priority_configured: false,
                    bound_thread: None,
                    dead_thread: None,
                })?;
                self.tcbs[(handle.id - 1) as usize].parent = parent_ref;
                Capability::for_object(CapType::Tcb, created_rights, handle)
            }
            CapType::Frame => {
                let handle = self.alloc_frame(FrameObject {
                    phys_base,
                    size_bits: object_size_bits,
                    owner_cspace_root: root_cnode,
                    mappings: [None; MAX_MAPPINGS],
                    dma_ref_count: 0,
                    pmm_order: None,
                })?;
                self.frames[(handle.id - 1) as usize].parent = parent_ref;
                Capability::for_object(CapType::Frame, created_rights, handle)
            }
            CapType::IoMem => {
                let handle = self.alloc_frame(FrameObject {
                    phys_base,
                    size_bits: object_size_bits,
                    owner_cspace_root: root_cnode,
                    mappings: [None; MAX_MAPPINGS],
                    dma_ref_count: 0,
                    pmm_order: None,
                })?;
                self.frames[(handle.id - 1) as usize].parent = parent_ref;
                Capability::for_object(CapType::IoMem, created_rights, handle)
            }
            // Orch4 step 2: sub-Untyped. `Foreign` provenance = never
            // returned to the PMM (the range belongs to the parent carve);
            // the slot's `ParentRef::Untyped` is what arms the step-1 rewind.
            CapType::Untyped => {
                let handle = self
                    .alloc_untyped(UntypedMemory::new_foreign(phys_base, object_size_bits))?;
                self.untypeds[(handle.id - 1) as usize].parent = parent_ref;
                Capability::for_object(CapType::Untyped, created_rights, handle)
            }
            _ => unreachable!("validated by validate_retype_request"),
        })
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
        // R0.8 §6: `Authority` caps are unconditionally non-delegable --
        // rejected before the GRANT check so the property does not depend
        // on the rights stamp (the insert funnel already forbids GRANT
        // on Authority; this makes COPY/MINT rejection unconditional).
        if source_cap.cap_type == CapType::Authority {
            return Err("Authority capabilities are not delegable");
        }
        if !source_cap.has_right(CapRights::GRANT) {
            return Err("source capability missing GRANT right");
        }
        if source_cap.cdt_node == CDT_NODE_NONE {
            return Err("source capability missing CDT node");
        }
        Ok(source_cap)
    }

    /// Whether `id` is a live registered CSpace root -- a domain
    /// boundary for the containment walk (F-24.8a-2).
    fn is_live_registered_root(&self, id: u64) -> bool {
        if id == 0 || id > MAX_REGISTRY_CNODES as u64 {
            return false;
        }
        let Some(slot) = self.cnodes.get((id - 1) as usize) else {
            return false;
        };
        if slot.object.is_none() {
            return false;
        }
        self.root_profiles
            .iter()
            .flatten()
            .any(|rec| rec.root_id == id && rec.root_gen == slot.generation)
    }

    /// F-24.8a-2 (§1.4): whether the CSpace rooted at `root_id`
    /// physically contains the CNode object `target` -- i.e. some CNode
    /// of the tree holds a cap naming `target`. Iterative DFS over the
    /// CNode object graph; the visited bitmap is registry-sized so
    /// cycles terminate. A cap naming a DIFFERENT registered root is a
    /// domain boundary -- that root's whole subtree belongs to its own
    /// CSpace, so the walk does not descend through it (otherwise every
    /// spawned domain's interior would attribute to the parent that
    /// holds its root cap, and no legal same-domain interior delegation
    /// could survive).
    ///
    /// Recorded bound (F-CAP-1-8): the scan does not re-check the
    /// naming cap's edge liveness -- a dead-edge CNode cap still
    /// attributes containment. The direction is over-conservative (a
    /// delegation may refuse as "foreign"), never permissive.
    fn cspace_reaches_cnode(&self, root_id: u64, target: u64) -> bool {
        if root_id == 0
            || root_id > MAX_REGISTRY_CNODES as u64
            || target == 0
            || target > MAX_REGISTRY_CNODES as u64
        {
            return false;
        }
        let mut visited = [0u64; MAX_REGISTRY_CNODES / 64];
        let mut stack: heapless::Vec<u64, MAX_REGISTRY_CNODES> = heapless::Vec::new();
        let seed = (root_id - 1) as usize;
        visited[seed / 64] |= 1u64 << (seed % 64);
        if stack.push(root_id).is_err() {
            return true; // unreachable (registry-sized) -- fail closed
        }
        while let Some(id) = stack.pop() {
            let Some(cnode) = self.cnode(id) else {
                continue;
            };
            for slot in 0..cnode.num_slots() {
                let Some(cap) = cnode.get(slot) else {
                    continue;
                };
                if cap.cap_type != CapType::CNode {
                    continue;
                }
                if cap.object_ref == target {
                    return true;
                }
                let child = cap.object_ref;
                if child == 0 || child > MAX_REGISTRY_CNODES as u64 {
                    continue;
                }
                if child != root_id && self.is_live_registered_root(child) {
                    continue; // domain boundary -- the subtree is not ours
                }
                let bit = (child - 1) as usize;
                if visited[bit / 64] & (1u64 << (bit % 64)) != 0 {
                    continue;
                }
                visited[bit / 64] |= 1u64 << (bit % 64);
                if stack.push(child).is_err() {
                    // Registry-bounded so unreachable -- treat as
                    // contained rather than drop a node mid-walk.
                    return true;
                }
            }
        }
        false
    }

    /// The root a destination CNode belongs to: a registered CSpace
    /// root is its own root (the cap's generation-exact handle). An
    /// interior CNode belongs to the registered root whose CSpace
    /// physically contains it -- reachability over the root registry's
    /// CNode-cap edges, not the caller's root (F-24.8a-2: a cap
    /// deposited into an interior node is addressable by every domain
    /// whose tree reaches it, so attribution must name the containing
    /// CSpace's root). One foreign container → that root; several →
    /// unattributable, delegation fails closed; none (or only the
    /// caller's own tree) → the caller's root -- the same-CSpace interior
    /// case is unchanged.
    fn dest_cnode_root_packed(
        &self,
        caller_root_id: u64,
        dest_cnode_cap: &Capability,
    ) -> Result<u64, &'static str> {
        if self.root_profile(dest_cnode_cap.object_handle()).is_some() {
            return Ok(pack_owner_root(
                dest_cnode_cap.object_ref,
                dest_cnode_cap.object_gen,
            ));
        }
        let target = dest_cnode_cap.object_ref;
        let mut foreign: Option<u64> = None;
        for rec in self.root_profiles.iter().flatten() {
            if rec.root_id == caller_root_id {
                continue;
            }
            let handle = ObjectHandle {
                id: rec.root_id,
                generation: rec.root_gen,
            };
            if !self.slot_matches_handle(CapType::CNode, handle) {
                continue;
            }
            if !self.cspace_reaches_cnode(rec.root_id, target) {
                continue;
            }
            match foreign {
                None => foreign = Some(pack_owner_root(rec.root_id, rec.root_gen)),
                Some(prev) if prev == pack_owner_root(rec.root_id, rec.root_gen) => {}
                Some(_) => {
                    return Err(
                        "destination CNode is reachable from multiple CSpace roots"
                    );
                }
            }
        }
        if let Some(packed) = foreign {
            return Ok(packed);
        }
        let caller_generation = self
            .cnodes
            .get((caller_root_id - 1) as usize)
            .map(|slot| slot.generation)
            .ok_or("invalid root CNode object")?;
        Ok(pack_owner_root(caller_root_id, caller_generation))
    }

    /// R0.8 §1.4 (INV-DD-3): a cap carrying device bindings delegates
    /// only inside its OwningRoot's CSpace under the live claim
    /// generation -- EVERY bound claim must still be live and owned by
    /// the destination's root (F-24.8a-1: a retype cap may carry one
    /// binding per covered device; all share the OwningRoot by
    /// construction). Returns the binding count for the caller's rebind
    /// preflight -- a legal derivation propagates every binding so the
    /// child stays confined. An unbound cap is not a device-resource
    /// cap (`Ok(None)`).
    fn delegation_binding_gate(
        &self,
        source: &Capability,
        caller_root_id: u64,
        dest_cnode_cap: &Capability,
    ) -> Result<Option<usize>, &'static str> {
        let bindings = ownership::bindings_of(source.cdt_node, source.cdt_gen);
        if bindings.is_empty() {
            return Ok(None);
        }
        let dest_root_packed = self.dest_cnode_root_packed(caller_root_id, dest_cnode_cap)?;
        for (device, bound_gen) in bindings.iter().copied() {
            match ownership::owner_of(&device) {
                Some((live_gen, owner))
                    if live_gen == bound_gen && owner == dest_root_packed => {}
                _ => {
                    return Err(
                        "device-resource capability delegation is confined to the owning root"
                    );
                }
            }
        }
        Ok(Some(bindings.len()))
    }

    pub(crate) fn copy_cap_to_cnode_slot(
        &mut self,
        root_cnode_id: u64,
        source_cptr: u64,
        dest_cnode_cptr: u64,
        dest_slot: usize,
    ) -> Result<(), &'static str> {
        let source_cap = self.resolve_source_grantable(root_cnode_id, source_cptr)?;
        let dest_cnode_cap = self.resolve_dest_cnode(root_cnode_id, dest_cnode_cptr)?;
        self.destination_slot_is_empty(dest_cnode_cap.object_ref, dest_slot)?;
        let binding = self.delegation_binding_gate(&source_cap, root_cnode_id, &dest_cnode_cap)?;
        if let Some(count) = binding {
            if ownership::claim_capacity_free().1 < count {
                return Err("device binding capacity exhausted");
            }
        }

        let mut child = source_cap
            .mint(source_cap.rights, source_cap.badge)
            .ok_or("failed to mint derived capability")?;
        let (cdt_node, cdt_gen) = Self::derive_cdt_node(source_cap.cdt_node, source_cap.cdt_gen)?;
        child.cdt_node = cdt_node;
        child.cdt_gen = cdt_gen;

        // §1.4: rebind before install -- a bound child must never exist
        // unbound (a binding-less device cap would launder past the gate).
        if binding.is_some()
            && ownership::rebind_cap(source_cap.cdt_node, source_cap.cdt_gen, cdt_node, cdt_gen)
                .is_err()
        {
            CDT.lock().revoke(cdt_node);
            return Err("device binding propagation failed");
        }
        if let Err(err) = self.insert_cap_slot(dest_cnode_cap.object_ref, dest_slot, child) {
            if binding.is_some() {
                ownership::unbind_cap(cdt_node, cdt_gen);
            }
            CDT.lock().revoke(cdt_node);
            return Err(err);
        }
        Ok(())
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
        let binding = self.delegation_binding_gate(&source_cap, root_cnode_id, &dest_cnode_cap)?;
        if let Some(count) = binding {
            if ownership::claim_capacity_free().1 < count {
                return Err("device binding capacity exhausted");
            }
        }

        let mut child = source_cap
            .mint(new_rights, badge)
            .ok_or("failed to mint derived capability")?;
        let (cdt_node, cdt_gen) = Self::derive_cdt_node(source_cap.cdt_node, source_cap.cdt_gen)?;
        child.cdt_node = cdt_node;
        child.cdt_gen = cdt_gen;

        if binding.is_some()
            && ownership::rebind_cap(source_cap.cdt_node, source_cap.cdt_gen, cdt_node, cdt_gen)
                .is_err()
        {
            CDT.lock().revoke(cdt_node);
            return Err("device binding propagation failed");
        }
        if let Err(err) = self.insert_cap_slot(dest_cnode_cap.object_ref, dest_slot, child) {
            if binding.is_some() {
                ownership::unbind_cap(cdt_node, cdt_gen);
            }
            CDT.lock().revoke(cdt_node);
            return Err(err);
        }
        Ok(())
    }

    /// Broker-mediated VirtIO capability delivery (Phase 4 G3): constructs the
    /// capability through the broker handoff table (mint-once, authorization
    /// enforced there) and installs it at `(dest_cnode, slot)` through the
    /// `insert_cap_slot` funnel -- REV-10: the funnel stamps a CDT root edge,
    /// so the installed cap participates in Phase-A revoke.
    #[cfg(any(feature = "virtio", test))]
    pub fn bind_virtio_to_cnode_slot(
        &mut self,
        root_cnode: ObjectHandle,
        dest_cnode_cptr: u64,
        dest_slot: usize,
        device_handle: u64,
        rights: CapRights,
    ) -> Result<(), &'static str> {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err("CSpace root is dead or recycled");
        }
        // F-24.8a-6 (§2.4 hardening): VIRTIO_BIND is claim-equivalent
        // (row 47) -- the caller root must carry the SystemManager
        // profile, the same gate SYS_DEVICE_CLAIM enforces. The R0.8
        // table does not print the gate on this row -- that is a
        // contract gap; claim-equivalence makes it required authority.
        if self.root_profile(root_cnode) != Some(RootCspaceProfile::SystemManager) {
            return Err("virtio bind caller root lacks the SystemManager profile");
        }
        let root_cnode_id = root_cnode.id;
        let dest_cnode_cap = self.resolve_dest_cnode(root_cnode_id, dest_cnode_cptr)?;
        self.destination_slot_is_empty(dest_cnode_cap.object_ref, dest_slot)?;

        // R0.8 §1.3 (row 47): VIRTIO_BIND is claim-equivalent for
        // handoff-table devices -- the named device joins the ownership
        // table under a fresh claim generation keyed to the destination
        // root, and the minted handle carries the binding. ANY existing
        // record (live, indeterminate, failed -- under any root) fails
        // closed per §1.5 exclusivity; the mint-once latch stays as the
        // second mechanism.
        let device = {
            let bdf = crate::virtio::handoff::with_entry(device_handle, |e| e.bdf)
                .ok_or("virtio device handle unknown")?;
            let bdf = PciBdf::new(bdf.segment, bdf.bus, bdf.device, bdf.function)
                .map_err(|_| "virtio device BDF is out of contract")?;
            DeviceId::pci(bdf)
        };
        if ownership::claim_state(&device).is_some() {
            return Err("device ownership is already recorded");
        }
        let cap = crate::virtio::handoff::mint_device_capability(device_handle, rights)
            .map_err(|_| "broker handoff rejected capability bind")?;
        let (ownership_free, binding_free) = ownership::claim_capacity_free();
        if ownership_free == 0 || binding_free == 0 {
            return Err("claim capacity exhausted");
        }
        let claim_gen =
            ownership::allocate_claim_generation().ok_or("claim generation exhausted")?;
        let dest_root_packed = self.dest_cnode_root_packed(root_cnode_id, &dest_cnode_cap)?;
        ownership::grant_ownership(device, claim_gen, dest_root_packed)
            .map_err(|_| "device ownership grant failed")?;
        let mut cap = cap;
        let installed = (|| -> Result<(), &'static str> {
            Self::ensure_root_cdt_node(&mut cap)?;
            self.insert_cap_slot(dest_cnode_cap.object_ref, dest_slot, cap.clone())?;
            ownership::bind_cap(cap.cdt_node, cap.cdt_gen, device, claim_gen)
                .map_err(|_| "device binding failed")?;
            Ok(())
        })();
        if installed.is_err() {
            // Fail-safe unwind: drop the cap if it was installed, revoke
            // the stamped node, unbind it, release the grant -- the latch
            // is NOT marked, so the handle stays bindable.
            let _ = self
                .cnode_mut(dest_cnode_cap.object_ref)
                .and_then(|cn| cn.remove(dest_slot));
            if cap.cdt_node != CDT_NODE_NONE {
                ownership::unbind_cap(cap.cdt_node, cap.cdt_gen);
                CDT.lock().revoke(cap.cdt_node);
            }
            ownership::release_ownership(&device, claim_gen);
            return Err("virtio bind failed to install");
        }
        crate::virtio::handoff::mark_handed_off(device_handle);
        Ok(())
    }

    // ─── R0.8 §2 / R0_E1 §3.7 row 70: SYS_DEVICE_CLAIM (Phase 24.3) ──

    /// The caller's root profile, keyed on the exact registry handle --
    /// `None` for a root this table never registered (a recycled CNode
    /// can never satisfy the generation, so stale records fail closed).
    pub(crate) fn root_profile(&self, root: ObjectHandle) -> Option<RootCspaceProfile> {
        self.root_profiles
            .iter()
            .flatten()
            .find(|rec| rec.root_id == root.id && rec.root_gen == root.generation)
            .map(|rec| rec.profile)
    }

    /// Record `profile` for the freshly-created root `handle`. One
    /// record per CNode id -- a slot reuse evicts the dead generation's
    /// record -- so the table bound equals the CNode registry bound and
    /// can never fill before it.
    pub(crate) fn register_root_profile(
        &mut self,
        root: ObjectHandle,
        profile: RootCspaceProfile,
    ) -> Result<(), &'static str> {
        let slot = self
            .root_profiles
            .iter_mut()
            .find(|rec| rec.map_or(true, |r| r.root_id == root.id))
            .ok_or("root profile table full")?;
        *slot = Some(RootProfileRecord {
            root_id: root.id,
            root_gen: root.generation,
            profile,
        });
        Ok(())
    }

    /// Insert `cap` as a CDT child of the claim anchor -- the same
    /// derive-and-install shape `mint_cap_to_cnode_slot` uses, minus
    /// the GRANT/delegation checks (claim-issued caps are minted, not
    /// delegated).
    fn insert_derived_cap(
        &mut self,
        cnode_id: u64,
        slot: usize,
        mut cap: Capability,
        anchor_node: u32,
        anchor_gen: u32,
    ) -> Result<Capability, &'static str> {
        let (node, edge_gen) = Self::derive_cdt_node(anchor_node, anchor_gen)?;
        cap.cdt_node = node;
        cap.cdt_gen = edge_gen;
        // F-CL-2: a refused install must unwind the derived edge -- the
        // same rollback arm the retype/mint/copy/IPC-deposit sites carry
        // (the cap arrives already stamped, so `insert_cap_slot`'s own
        // minted_edge arm never reaches `node`). Until now the only
        // thing collecting the leak was `device_claim`'s anchor cascade.
        if let Err(err) = self.insert_cap_slot(cnode_id, slot, cap.clone()) {
            CDT.lock().revoke(node);
            return Err(err);
        }
        Ok(cap)
    }

    /// Install one §2.2 window entry as a CDT child of the claim anchor.
    /// An `IoMem` entry allocates its Frame/IoMem registry object first --
    /// on a failed insert the object is freed directly, since the
    /// anchor-revoke unwind only reaches objects a cap already names.
    fn install_claim_slot(
        &mut self,
        cnode_id: u64,
        slot: usize,
        entry: ClaimSlot,
        anchor_node: u32,
        anchor_gen: u32,
        owner_root: ObjectHandle,
        packed_target: u64,
    ) -> Result<Capability, &'static str> {
        let cap = match entry {
            ClaimSlot::IoMem { phys, size_bits } => {
                let handle = self.alloc_frame(FrameObject {
                    phys_base: PhysAddr::new(phys),
                    size_bits,
                    owner_cspace_root: owner_root,
                    mappings: [None; MAX_MAPPINGS],
                    dma_ref_count: 0,
                    pmm_order: None,
                })?;
                // Same curated mask as the `DeviceHandle` sibling
                // (§4 row 13) -- EXECUTE has no consumer on IoMem.
                let cap = Capability::for_object(
                    CapType::IoMem,
                    CapRights::RWG | CapRights::REVOKE,
                    handle,
                );
                return match self.insert_derived_cap(
                    cnode_id,
                    slot,
                    cap,
                    anchor_node,
                    anchor_gen,
                ) {
                    Ok(cap) => Ok(cap),
                    Err(err) => {
                        self.frames[(handle.id - 1) as usize].object = None;
                        Err(err)
                    }
                };
            }
            ClaimSlot::Interrupt { line, authored } => {
                // Singleton encoding (§5): `(end << 16) | start` with
                // start == end -- the singleton-bind row's only legal
                // shape. 36.5 (A-36-3): an authored record rides the
                // cap's upper `object_ref` dword so the bind door can
                // program the authored trigger/polarity/destination.
                // Same curated mask as the `DeviceHandle` sibling --
                // EXECUTE has no consumer on Interrupt.
                let cap = Capability::new(
                    CapType::Interrupt,
                    CapRights::RWG | CapRights::REVOKE,
                    ((line as u64) << 16) | line as u64,
                );
                match authored {
                    Some(config) => cap.with_interrupt_authored(InterruptAuthored {
                        dest: config.dest,
                        level: matches!(config.trigger, IrqTrigger::Level),
                        active_low: matches!(config.polarity, IrqPolarity::ActiveLow),
                    }),
                    None => cap,
                }
            }
            ClaimSlot::Authority(class) => Capability::new(
                CapType::Authority,
                CapRights::RW,
                class.as_u8() as u64,
            ),
            // §4 row 13 (F-24.8a-5): the claim-installed device handle
            // carries the fixed R|W|G|V mask -- identical to the
            // `SYS_VIRTIO_BIND` mint -- not the unrestricted ALL stamp.
            // P26-R4: `Some` mints the working handle -- `object_ref` is
            // the `VIRTIO_DEVICES` index the use-verbs index -- `None`
            // keeps the tagged-inert packed target.
            ClaimSlot::DeviceHandle { handoff_index } => Capability::new(
                CapType::VirtioDevice,
                CapRights::RWG | CapRights::REVOKE,
                match handoff_index {
                    Some(index) => index,
                    None => packed_target | CLAIM_HANDLE_TAG,
                },
            ),
        };
        let installed = self.insert_derived_cap(cnode_id, slot, cap, anchor_node, anchor_gen)?;
        // P26-R5: the claim-minted working handle consumes the entry's
        // mint-once latch on install -- `SYS_VIRTIO_BIND` on the same
        // BDF then fails closed for the claim's life (claim exclusivity
        // is the `claim_state` record; the latch is the symmetric
        // mechanism the bind path already consults). A mid-install
        // unwind or claim teardown releases it -- the sweep's
        // `release_swept_handoff_latch`.
        Self::claim_handle_installed(&entry);
        Ok(installed)
    }

    /// P26-R5 latch arm for a successfully installed claim slot --
    /// `mark_handed_off` when the slot minted a working handle. Gated
    /// like `claim_handoff_index`: no handoff table exists on
    /// non-virtio profiles (`handoff_index` is always `None` there).
    #[cfg(any(feature = "virtio", test))]
    fn claim_handle_installed(entry: &ClaimSlot) {
        if let ClaimSlot::DeviceHandle {
            handoff_index: Some(index),
        } = *entry
        {
            crate::virtio::handoff::mark_handed_off(index);
        }
    }

    /// Non-virtio profiles mint no working handles -- nothing to latch.
    #[cfg(not(any(feature = "virtio", test)))]
    fn claim_handle_installed(_entry: &ClaimSlot) {}

    /// R0.8 §2 / ADR-0011: `SYS_DEVICE_CLAIM` -- mint a device's whole
    /// declared resource set into the target CNode window under
    /// ownership, every installed cap CDT-child of the `BROKER_FACING`
    /// anchor deposited at the caller-root slot `anchor_slot` (so one
    /// `CNODE_REVOKE(anchor)` cascades the whole claim generation).
    ///
    /// Atomicity (§2.3): every fallible check runs before the first
    /// mutation; a mid-install failure revokes the anchor subtree --
    /// the CDT cascade plus the sweep removes every installed cap and
    /// the reclaim pass frees minted registry objects. Ownership and
    /// cap bindings publish only after the whole window installed.
    /// Returns the claim generation (§2.5) for RDX write-back.
    pub(crate) fn device_claim(
        &mut self,
        caller_root: &Capability,
        packed_target: u64,
        target_cnode_cptr: u64,
        base_slot: u64,
        access: u64,
        anchor_slot: u64,
    ) -> Result<u32, ClaimError> {
        // 1. Decode -- a malformed encoding fails closed before any state.
        let target = decode_claim_target(packed_target)?;

        // §1.5: Exclusive(0) and Shared(1) are the only encodings; a
        // Shared claim resolves like Exclusive until a per-class
        // sharing row is amended in.
        if access > crate::syscall::CLAIM_ACCESS_SHARED {
            return Err(ClaimError::Invalid("claim access value is out of contract"));
        }

        // 2. Caller gate (§2.4): the claim is init's provisioning verb --
        // SystemManager root profile only.
        if self.root_profile(caller_root.object_handle()) != Some(RootCspaceProfile::SystemManager)
        {
            return Err(ClaimError::Invalid(
                "claim caller root lacks the SystemManager profile",
            ));
        }

        // 3. Inventory resolution: the frozen device tree is the only
        // claimable set -- an absent record (or no installed inventory
        // at all) is DEVICE_UNKNOWN.
        let tree = claim_inventory_tree();
        let (resources, authority_class, dma_covered) = match target {
            ClaimTarget::Device(id) => {
                let device = tree
                    .and_then(|tree| tree.device(&id))
                    .ok_or(ClaimError::Unknown)?;
                // P25-R6 (DMAR→inventory join): a PCI endpoint mints DMA
                // authority only when a registered IOMMU unit's declared
                // scope contains it -- `resolve_protection` scope-exactness,
                // never segment-or-include-all or declaration alone. DMAR
                // never scopes `Platform` ids, so their declared scope
                // continues to gate the mint directly.
                // A-M38-2 row 13: the same `dma_scope_installable` the
                // page publication consults -- corroborate's window now
                // counts exactly the slot run this plan installs.
                let dma_covered = tree
                    .map(|tree| dma_scope_installable(tree, &id))
                    .unwrap_or(false);
                (Some(*device.resources()), None, dma_covered)
            }
            ClaimTarget::Authority(record_id) => {
                let record = tree
                    .and_then(|tree| tree.authority_record(record_id))
                    .ok_or(ClaimError::Unknown)?;
                (None, Some(record.grant_class()), false)
            }
        };

        // 4. Ownership/lifecycle (§2.6): Live → CLAIMED under ANY root
        // (a same-root duplicate is CLAIMED, never idempotent success);
        // Indeterminate/Failed are typed and terminal for this call.
        // A removed record IS `Revoked` -- re-claimable by absence.
        let ownership_key = target.ownership_key();
        match ownership::claim_state(&ownership_key) {
            Some(ClaimRecordState::Live) => return Err(ClaimError::Claimed),
            Some(ClaimRecordState::Indeterminate) => return Err(ClaimError::Indeterminate),
            Some(ClaimRecordState::Failed) => return Err(ClaimError::Failed),
            None => {}
        }

        // 5. Target resolution: the caller-addressed cptr must name a
        // live CNode cap carrying WRITE -- cap plumbing, u64::MAX.
        let dest_cnode_cap = self
            .resolve_dest_cnode(caller_root.object_ref, target_cnode_cptr)
            .map_err(ClaimError::CapPlumbing)?;
        if !self.cap_usable(&dest_cnode_cap) {
            return Err(ClaimError::CapPlumbing(
                "claim target CNode is dead or recycled",
            ));
        }
        let target_root = dest_cnode_cap.object_handle();

        // §1.4/§2.4: OwningRoot is "the target CNode's root" -- defined
        // only when the target IS a CSpace root. A bare CNode can be
        // aliased by many roots, so no unique enclosing root exists to
        // record; a non-root target has no contract-defined OwningRoot
        // and fails closed.
        if self.root_profile(target_root).is_none() {
            return Err(ClaimError::Invalid(
                "claim target CNode is not a registered CSpace root",
            ));
        }

        // 6. The install plan, in §2.2 window order: IoMem per declared
        // MMIO window, one singleton Interrupt per declared ISA source
        // (§5: MSI/MSI-X sources deliver no cap from the claim -- the
        // named path is now ABI row 77 `SYS_INTERRUPT_MSI_BIND`, A-36-2,
        // minted door-side per vector), DEVICE_DMA authority iff the
        // record declares a DMA scope and (PCI endpoints -- P25-R6) an
        // IOMMU unit's scope covers the device, then the pure
        // VirtioDevice handle. A namespace-2 claim installs only the record's
        // Authority cap -- an authority record is not a device.
        let mut plan: heapless::Vec<ClaimSlot, MAX_CLAIM_WINDOW> = heapless::Vec::new();
        if let Some(class) = authority_class {
            plan.push(ClaimSlot::Authority(class))
                .map_err(|_| ClaimError::Failed)?;
        }
        if let Some(resources) = resources {
            let mut mmio_mints = 0usize;
            for window in resources.mmio_windows() {
                let len = window.len();
                // F-24.8a-4 / 26.5, lifted by 33.3 (DQ-33-3) and again
                // by 38.1 (A-38-1 / DQ-38-3(a)): the claim mints one
                // IoMem cap per maximal *admitted* aligned chunk of a
                // declared window -- granules {12,21,30} only, so a
                // small page-window mints per-page exactly as before
                // (P38-R3), a misaligned extent degrades to chunk
                // granularity honestly, never silently coalesces. The
                // only mappable shape is still a 4 KiB-aligned
                // page-multiple extent (enforced at `MmioWindow`
                // construction and belted here). The window's
                // `phys + len` cannot wrap (construction), so the
                // chunk bases can't either. A record whose declared
                // mint count exceeds [`MAX_CLAIM_IOMEM_MINTS`] is
                // terminally unsatisfiable: DEVICE_FAILED, never a
                // silently truncated install set. The mint count is
                // the SAME enumerator `ddenv::window_chunk_count`
                // publishes -- occupancy cannot diverge from the plan.
                if !veridian_shared::ddenv::window_mintable(window.phys(), len) {
                    // The defect is permanent for this record, so the
                    // claim is terminally unsatisfiable: DEVICE_FAILED,
                    // recorded nowhere (it is a declare-time defect,
                    // not a lifecycle transition).
                    return Err(ClaimError::Failed);
                }
                let mut cursor = 0u64;
                while cursor < len {
                    let chunk_phys = window.phys() + cursor;
                    let size_bits = veridian_shared::ddenv::iomem_chunk_size_bits(
                        chunk_phys,
                        len - cursor,
                    );
                    mmio_mints += 1;
                    if mmio_mints > MAX_CLAIM_IOMEM_MINTS {
                        // A record whose declared IoMem set exceeds
                        // the mint budget is terminally unsatisfiable
                        // -- refused before any chunk lands in the plan.
                        return Err(ClaimError::Failed);
                    }
                    plan.push(ClaimSlot::IoMem {
                        phys: chunk_phys,
                        size_bits,
                    })
                    .map_err(|_| ClaimError::Failed)?;
                    cursor += 1u64 << size_bits;
                }
            }
            for source in resources.irq_sources() {
                if let InterruptSource::LegacyIsaLine { line } = source.source() {
                    // A-36-3: the authored config rides the source's
                    // record -- the cap the claim mints carries it.
                    plan.push(ClaimSlot::Interrupt {
                        line,
                        authored: resources.irq_config(source.source()),
                    })
                    .map_err(|_| ClaimError::Failed)?;
                }
            }
            if resources.dma_scope().is_some() && dma_covered {
                plan.push(ClaimSlot::Authority(AuthorityGrantClass::DeviceDma))
                    .map_err(|_| ClaimError::Failed)?;
            }
            // P26-R4 (claim↔handoff join): a PCI-BDF target whose BDF
            // names an ACTIVE `VIRTIO_DEVICES` entry mints the working
            // handle -- `object_ref` is the entry's table index so the
            // `SYS_VIRTIO_*` verbs resolve it exactly like a
            // `SYS_VIRTIO_BIND` mint; every other target keeps the
            // tagged-inert encoding.
            let handoff_index = claim_handoff_index(&target);
            plan.push(ClaimSlot::DeviceHandle { handoff_index })
                .map_err(|_| ClaimError::Failed)?;
        }
        let window_count = plan.len();

        // 7. Preflight -- every capacity/slot failure resolves BEFORE the
        // first mutation (§2.3). The ABI's CLAIM_INVALID row covers a
        // bad slot window / unusable anchor slot; resolution and
        // capacity failures are u64::MAX plumbing.
        let anchor_slot = usize::try_from(anchor_slot)
            .map_err(|_| ClaimError::Invalid("claim anchor slot is out of range"))?;
        self.destination_slot_is_empty(caller_root.object_ref, anchor_slot)
            .map_err(|_| {
                ClaimError::Invalid("claim anchor slot is occupied or out of range")
            })?;

        let base_slot = usize::try_from(base_slot)
            .map_err(|_| ClaimError::Invalid("claim window base is out of range"))?;
        let target_num_slots = self
            .cnode(target_root.id)
            .ok_or(ClaimError::CapPlumbing("claim target CNode object missing"))?
            .num_slots();
        if base_slot
            .checked_add(window_count)
            .map_or(true, |end| end > target_num_slots)
        {
            return Err(ClaimError::Invalid("claim window exceeds the target CNode"));
        }
        for i in 0..window_count {
            self.destination_slot_is_empty(target_root.id, base_slot + i)
                .map_err(|_| ClaimError::Invalid("claim window slot is occupied"))?;
        }
        // Self-claim corner: the anchor must not land inside the window
        // it parents (only possible when target == caller root).
        if target_root.id == caller_root.object_ref
            && anchor_slot >= base_slot
            && anchor_slot < base_slot + window_count
        {
            return Err(ClaimError::Invalid(
                "claim anchor slot overlaps the install window",
            ));
        }
        let (ownership_free, bindings_free) = ownership::claim_capacity_free();
        if ownership_free == 0 || bindings_free < window_count + 1 {
            return Err(ClaimError::CapPlumbing(
                "claim bookkeeping storage is exhausted",
            ));
        }
        if CDT.lock().available() < window_count + 1 {
            return Err(ClaimError::CapPlumbing("CDT capacity exhausted for claim"));
        }
        // IoMem caps mint one Frame registry object PER CHUNK of
        // every declared window -- the capacity check counts chunks,
        // not windows (A-38-1: the mint and DDENV share the
        // `window_chunk_count` enumerator).
        let mmio_count = resources.map_or(0, |r| {
            r.mmio_windows()
                .map(|w| veridian_shared::ddenv::window_chunk_count(w.phys(), w.len()) as usize)
                .sum()
        });
        let free_frames = self
            .frames
            .iter()
            .filter(|slot| slot.object.is_none() && slot.generation != GEN_RETIRED)
            .count();
        if free_frames < mmio_count {
            return Err(ClaimError::CapPlumbing(
                "frame registry exhausted for claim",
            ));
        }

        // 8. Generation (§2.5): one fresh u32 per claim -- allocated from
        // the ownership table's leaf mutex. A generation burned by a
        // failed install is a harmless gap; it can never be reused.
        let claim_gen = ownership::allocate_claim_generation()
            .ok_or(ClaimError::CapPlumbing("claim generation space exhausted"))?;

        // 9. Anchor: Authority(BROKER_FACING), fixed R|W, into the
        // caller's root -- the funnel stamps it a CDT ROOT node, the
        // subtree root every installed cap derives from (ADR-0011).
        let anchor_cap = Capability::new(
            CapType::Authority,
            CapRights::RW,
            AuthorityGrantClass::BrokerFacing.as_u8() as u64,
        );
        if let Err(err) = self.insert_cap_slot(caller_root.object_ref, anchor_slot, anchor_cap)
        {
            return Err(ClaimError::CapPlumbing(err));
        }
        // F-SD-4 (corr-w25-space-doors): the post-install re-read used
        // to discard the verify-vs-install skew -- a missing read-back
        // meant the anchor never landed as verified, yet the stamped
        // cap stayed installed and unreferenced. The miss arm now
        // erases it before refusing, like every sibling unwind below.
        let anchor = match self
            .cnode(caller_root.object_ref)
            .and_then(|cnode| cnode.get(anchor_slot))
        {
            Some(cap) => cap,
            None => {
                let err = ClaimError::CapPlumbing("claim anchor slot lost after install");
                let _ = self.revoke_cap_in_slot(caller_root.object_ref, anchor_slot as u64);
                return Err(err);
            }
        };
        let (anchor_node, anchor_gen) = (anchor.cdt_node, anchor.cdt_gen);

        // 10. Install -- any failure unwinds through the anchor's own
        // cascade: revoking it frees the subtree, the sweep removes the
        // installed caps from every CNode, and the reclaim pass frees
        // the minted registry objects. Zero observable partial state.
        let mut installed: heapless::Vec<(u32, u32), MAX_CLAIM_WINDOW> = heapless::Vec::new();
        let mut install_failed: Option<&'static str> = None;
        for (i, entry) in plan.iter().enumerate() {
            match self.install_claim_slot(
                target_root.id,
                base_slot + i,
                *entry,
                anchor_node,
                anchor_gen,
                target_root,
                packed_target,
            ) {
                Ok(cap) => {
                    let _ = installed.push((cap.cdt_node, cap.cdt_gen));
                }
                Err(err) => {
                    install_failed = Some(err);
                    break;
                }
            }
        }
        if let Some(err) = install_failed {
            let _ = self.revoke_cap_in_slot(caller_root.object_ref, anchor_slot as u64);
            return Err(ClaimError::CapPlumbing(err));
        }

        // 11. Publication -- ownership then bindings, only after the
        // whole window installed. Preflighted capacity makes these
        // infallible in practice; a failure still unwinds fully.
        if ownership::grant_ownership(
            ownership_key,
            claim_gen,
            pack_owner_root(target_root.id, target_root.generation),
        )
        .is_err()
        {
            let _ = self.revoke_cap_in_slot(caller_root.object_ref, anchor_slot as u64);
            return Err(ClaimError::CapPlumbing("claim ownership storage failed"));
        }
        let mut published: heapless::Vec<(u32, u32), { MAX_CLAIM_WINDOW + 1 }> =
            heapless::Vec::new();
        let _ = published.push((anchor_node, anchor_gen));
        for &edge in installed.iter() {
            let _ = published.push(edge);
        }
        let mut bind_failed = false;
        for &(node, edge_gen) in published.iter() {
            if ownership::bind_cap(node, edge_gen, ownership_key, claim_gen).is_err() {
                bind_failed = true;
                break;
            }
        }
        if bind_failed {
            // Roll back exactly what published: bindings first, then the
            // ownership record, then the caps via the anchor cascade.
            for &(node, edge_gen) in published.iter() {
                let _ = ownership::unbind_cap(node, edge_gen);
            }
            let _ = ownership::release_ownership(&ownership_key, claim_gen);
            let _ = self.revoke_cap_in_slot(caller_root.object_ref, anchor_slot as u64);
            return Err(ClaimError::CapPlumbing("claim binding storage failed"));
        }

        Ok(claim_gen)
    }

    /// A-32-4 (row 75) `SYS_DEVICE_CFG` -- the claimed-function
    /// config-space door. `RAX`-visible contract: `Ok(dword)` for reads,
    /// `Ok(0)` for writes; the syscall arm returns the read value in RDX.
    ///
    /// Gates: `VirtioDevice` cap with the direction's right (READ for
    /// dir 0, WRITE for dir 1) + live CDT node -- CDT liveness IS the
    /// live claim generation; the bound claim (`ownership::binding_of`
    /// on the cap's CDT edge) must be live and owned by the caller's
    /// root (`owner_of` gen + packed-root match).
    ///
    /// BDF resolution (ratified dual-mint): an untagged `object_ref`
    /// names a `VIRTIO_DEVICES` entry -- read out its BDF, inactive
    /// entries refuse; a `CLAIM_HANDLE_TAG`-tagged `object_ref` decodes
    /// as a packed claim target and must land on `DeviceId::Pci`.
    ///
    /// Reads reach any dword offset below 0x1000; writes reach
    /// `PCI_COMMAND_CFG_OFFSET` (masked to `PCI_COMMAND_DOOR_MASK`) or
    /// the walked cap-`0x11` base (masked to `MSIX_MSG_CTRL_DOOR_MASK`
    /// -- 36.4's Enable + Function Mask only, journaled).
    #[cfg(any(feature = "virtio", test))]
    pub(crate) fn device_cfg(
        &mut self,
        root_cnode: ObjectHandle,
        device_cptr: u64,
        offset: u64,
        dir: u64,
        value: u64,
    ) -> Result<u64, ClaimError> {
        if offset >= 0x1000 || offset & 0x3 != 0 {
            return Err(ClaimError::Invalid("device cfg offset is not a dword index"));
        }
        if dir != crate::syscall::DEVICE_CFG_DIR_READ
            && dir != crate::syscall::DEVICE_CFG_DIR_WRITE
        {
            return Err(ClaimError::Invalid("device cfg direction is out of contract"));
        }
        if dir == crate::syscall::DEVICE_CFG_DIR_WRITE && (value >> 32) != 0 {
            return Err(ClaimError::Invalid("device cfg write value exceeds a dword"));
        }
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(ClaimError::CapPlumbing("CSpace root is dead or recycled"));
        }
        let cap = self
            .lookup_slot_cap(root_cnode.id, device_cptr)
            .ok_or(ClaimError::CapPlumbing("device cfg cap not found"))?;
        if cap.cap_type != CapType::VirtioDevice {
            return Err(ClaimError::CapPlumbing("device cfg cap is not a device handle"));
        }
        let need_right = if dir == crate::syscall::DEVICE_CFG_DIR_WRITE {
            CapRights::WRITE
        } else {
            CapRights::READ
        };
        if !cap.has_right(need_right) {
            return Err(ClaimError::CapPlumbing("device cfg cap missing the direction's right"));
        }
        if cap.cdt_node == CDT_NODE_NONE || !CDT.lock().is_valid_at(cap.cdt_node, cap.cdt_gen) {
            return Err(ClaimError::CapPlumbing("device cfg cap is dead"));
        }
        // Owner match: the cap's bound claim must name THIS device, be
        // live, and be owned by the caller's root -- foreign roots and
        // dead generations refuse here even though the cap above reads
        // healthy.
        if !virtio_handle_names_live_entry(&cap) {
            return Err(ClaimError::CapPlumbing(
                "device cfg handle is stale (slot reused)",
            ));
        }
        let (device, bound_gen) = ownership::binding_of(cap.cdt_node, cap.cdt_gen)
            .ok_or(ClaimError::CapPlumbing("device cfg cap is not claim-bound"))?;
        let caller_packed = ownership::pack_owner_root(root_cnode.id, root_cnode.generation);
        match ownership::owner_of(&device) {
            Some((live_gen, owner)) if live_gen == bound_gen && owner == caller_packed => {}
            _ => {
                return Err(ClaimError::CapPlumbing(
                    "caller does not own the claim generation",
                ));
            }
        }

        let bdf = if cap.object_ref & CLAIM_HANDLE_TAG != 0 {
            match decode_claim_target(cap.object_ref & !CLAIM_HANDLE_TAG)? {
                ClaimTarget::Device(DeviceId::Pci(pci_bdf)) => crate::pci::device::Bdf {
                    segment: pci_bdf.segment(),
                    bus: pci_bdf.bus(),
                    device: pci_bdf.device(),
                    function: pci_bdf.function(),
                },
                _ => {
                    return Err(ClaimError::Invalid(
                        "device cfg handle resolves a non-PCI target",
                    ));
                }
            }
        } else {
            match crate::virtio::handoff::with_entry(cap.object_ref, |e| (e.active, e.bdf)) {
                Some((true, bdf)) => bdf,
                Some((false, _)) => return Err(ClaimError::Unknown),
                None => {
                    return Err(ClaimError::CapPlumbing(
                        "device cfg handle names no handoff entry",
                    ));
                }
            }
        };

        let offset16 = offset as u16;
        if dir == crate::syscall::DEVICE_CFG_DIR_READ {
            crate::pci::ecam::door_cfg_read(bdf, offset16)
                .map(u64::from)
                .map_err(|_| ClaimError::Unknown)
        } else {
            let value32 = value as u32;
            if offset16 == crate::syscall::PCI_COMMAND_CFG_OFFSET as u16 {
                if value32 & !(crate::syscall::PCI_COMMAND_DOOR_MASK as u32) != 0 {
                    return Err(ClaimError::Invalid(
                        "device cfg write sets bits outside the command mask",
                    ));
                }
                return crate::pci::ecam::door_cfg_write_command(bdf, value32)
                    .map(|_| 0u64)
                    .map_err(|_| ClaimError::Unknown);
            }
            // 36.4's bounded second target: the MSI-X message-control
            // dword -- the function's walked cap chain must carry a
            // 0x11 cap AT this offset, and the value may only set
            // Enable + Function Mask.
            // R-MM-RRC-1-3 (a-mm-rrc-corr): a walk that cannot run
            // (transient ECAM refusal, unresolved door table) is a
            // door failure -- `Unknown` -- not "the cap is absent".
            let msix_off = match crate::pci::ecam::door_msix_cap_offset(bdf) {
                Ok(v) => v,
                Err(_) => return Err(ClaimError::Unknown),
            };
            if msix_off != Some(offset16) {
                return Err(ClaimError::Invalid(
                    "device cfg writes reach PCI_COMMAND or the MSI-X message-control dword only",
                ));
            }
            if value32 & !(crate::syscall::MSIX_MSG_CTRL_DOOR_MASK as u32) != 0 {
                return Err(ClaimError::Invalid(
                    "device cfg msix write sets bits outside Enable + Function Mask",
                ));
            }
            crate::pci::ecam::door_cfg_write_msix_mc(bdf, offset16, value32)
                .map(|_| {
                    crate::serial_println!(
                        "[SYSCALL] SYS_DEVICE_CFG: msix mc bdf={} off={:#x} enable={} fmask={}",
                        bdf,
                        offset16,
                        (value32 >> 31) & 1,
                        (value32 >> 30) & 1,
                    );
                    0u64
                })
                .map_err(|_| ClaimError::Unknown)
        }
    }

    /// Non-virtio profiles mint no claim handles and mount no ECAM --
    /// the door cannot resolve, fail-closed on the plumbing band.
    #[cfg(not(any(feature = "virtio", test)))]
    pub(crate) fn device_cfg(
        &mut self,
        _root_cnode: ObjectHandle,
        _device_cptr: u64,
        _offset: u64,
        _dir: u64,
        _value: u64,
    ) -> Result<u64, ClaimError> {
        Err(ClaimError::CapPlumbing(
            "device cfg door needs the PCI/virtio profile",
        ))
    }

    /// A-EXP-IRQ-1 (ABI row 88, `SYS_IRQ_CONTROL`): the IOAPIC
    /// mint+bind door -- `(control_cptr, vector, notification, badge,
    /// out_slot)` mints the per-line IrqHandler object (a singleton
    /// `Interrupt` cap, CDT child of the control cap's edge) at
    /// `out_slot` and binds its line to `notification` in one hold.
    ///
    /// Authority is the control cap itself: `Interrupt` + `GRANT`,
    /// live CDT edge, and an encoded `(end << 16) | start` range that
    /// covers `line = vector - 32`. The bootstrap global `0xFF0000`
    /// cap, a minted sub-range, and a claim-minted singleton all
    /// qualify -- delegation is the existing mint/subdivision
    /// machinery, so no profile gate is needed.
    ///
    /// Gate order is typed and fixed: vector window, badge nonzero,
    /// control-cap type/rights/edge, coverage, notification type/
    /// WRITE/liveness, `out_slot` empty, then under the
    /// `BOUND_INTERRUPTS` hold the per-line dedupe (`Bound`) and
    /// registry space (`Denied`). The binding installs masked
    /// (mask-on-arrival); `SYS_IRQ_ACK` on the minted handler re-arms
    /// the line -- `irq_ack_allowed` admits it verbatim: claim-bound
    /// control caps record `claim` and the minted edge is
    /// `bind_cap`'d to the same claim, unclaimed controls take the
    /// singleton-edge leg.
    ///
    /// The RTE program is bare-metal-only -- the host harness mounts
    /// no `crate::arch::x86_64::ioapic`, so under cfg(test) the leg
    /// compiles out; every refusal reachable without MMIO stays live.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn irq_control(
        &mut self,
        root_cnode: ObjectHandle,
        control_cptr: u64,
        vector: u64,
        notification_cptr: u64,
        badge: u64,
        out_slot: u64,
    ) -> Result<u16, IrqControlError> {
        // 1. Vector window -- scalar, before any cap work. Servable:
        //    33..=151 (IOAPIC lines 1..=119 at `vector - 32`).
        //    <32 reserved exceptions, 32 the kernel-owned LAPIC timer
        //    (an IOAPIC line-0 bind would land on `timer_tick` and
        //    never deliver -- refused, not wedged), 152..=167 the
        //    row-77 MSI band, 168..=249 unrouted IDT space,
        //    250..=254 the kernel IPI cluster, 255 spurious.
        let line = match vector {
            33..=151 => (vector - 32) as u16,
            _ => {
                return Err(IrqControlError::Vector(
                    "vector outside the servable IOAPIC window",
                ));
            }
        };
        // 2. Badge -- scalar. A zero-bit signal can never wake a
        //    waiter; refuse at bind rather than wedge the line.
        if badge == 0 {
            return Err(IrqControlError::Badge);
        }
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(IrqControlError::Denied("CSpace root is dead or recycled"));
        }
        // 3. Control cap -- the IRQControl authority: Interrupt +
        //    GRANT on a live CDT edge.
        let control_cap = self
            .lookup_slot_cap(root_cnode.id, control_cptr)
            .ok_or(IrqControlError::Denied("IRQ control cap not found"))?;
        if control_cap.cap_type != CapType::Interrupt {
            return Err(IrqControlError::Denied(
                "IRQ control cap is not an Interrupt cap",
            ));
        }
        if !control_cap.has_right(CapRights::GRANT) {
            return Err(IrqControlError::Denied("IRQ control cap missing GRANT"));
        }
        if control_cap.cdt_node == CDT_NODE_NONE
            || !CDT.lock().is_valid_at(control_cap.cdt_node, control_cap.cdt_gen)
        {
            return Err(IrqControlError::Denied("IRQ control cap is dead"));
        }
        // 4. Coverage -- the cap's encoded `(end << 16) | start` range
        //    must cover the line (the same check mint subdivision
        //    applies; a singleton covers exactly its own line).
        let range = control_cap.object_ref & 0xFFFF_FFFF;
        let (range_start, range_end) = ((range & 0xFFFF) as u16, (range >> 16) as u16);
        if line < range_start || line > range_end {
            return Err(IrqControlError::Denied(
                "line outside the control cap's range",
            ));
        }
        // 5. Notification -- WRITE is the signal right (rows 32/77);
        //    READ is not required.
        let notification_cap = self
            .lookup_slot_cap(root_cnode.id, notification_cptr)
            .ok_or(IrqControlError::Denied("IRQ notification cap not found"))?;
        if notification_cap.cap_type != CapType::Notification
            || !notification_cap.has_right(CapRights::WRITE)
        {
            return Err(IrqControlError::Denied(
                "IRQ notification is not a writable Notification cap",
            ));
        }
        if !self.cap_usable(&notification_cap) {
            return Err(IrqControlError::Denied("IRQ notification cap is dead"));
        }
        // 6. Destination slot -- empty in the caller's root.
        let out_slot_idx = usize::try_from(out_slot)
            .map_err(|_| IrqControlError::Denied("out_slot does not fit"))?;
        self.destination_slot_is_empty(root_cnode.id, out_slot_idx)
            .map_err(IrqControlError::Denied)?;

        // The control cap's claim mirror decides the binding's claim
        // leg: claim-bound ⇒ the claim-death sweep + the claim ack leg
        // apply verbatim; unclaimed ⇒ the singleton-edge ack leg.
        let claim = ownership::binding_of(control_cap.cdt_node, control_cap.cdt_gen);

        // 7. Dedupe + insert under the registry hold -- the per-line
        //    handler object is allocated once: a live binding on the
        //    line is `Bound`, a full registry `Denied`. Dedupe is on
        //    `msi == None` entries so reserved-band MSI bindings
        //    (whose `irq` field carries vectors 152..=167) can never
        //    collide with IOAPIC lines.
        // F-IRQ-1: every thread-side BOUND_INTERRUPTS hold runs inside
        // `without_interrupts` -- the ISR's `trigger_hardware_interrupt`
        // takes the same leaf lock bare at IF=0, so an IF=1 hold
        // preempted by that IRQ would deadlock the same CPU (the
        // ORPHANED_MSI_ROUTES precedent in abi.rs).
        let irq_insert = {
            let mut hold = || -> Result<(), IrqControlError> {
                let mut registry = crate::syscall::BOUND_INTERRUPTS.lock();
                let duplicate = registry
                    .iter()
                    .flatten()
                    .any(|bound| bound.msi.is_none() && bound.irq == line);
                if duplicate {
                    return Err(IrqControlError::Bound);
                }
                let mut placed = false;
                for slot in registry.iter_mut() {
                    if slot.is_none() {
                        *slot = Some(crate::syscall::BoundInterrupt {
                            irq: line,
                            notification: notification_cap.clone(),
                            badge,
                            claim,
                            msi: None,
                            // F-EXPIRQ-REV-2: the minted handler lands at
                            // step 10 -- `None` marks the in-flight mint
                            // window; a door failure unwinds the entry, so
                            // the reap never sees a `None` zombie.
                            handler: None,
                        });
                        placed = true;
                        break;
                    }
                }
                if !placed {
                    return Err(IrqControlError::Denied(
                        "bound-interrupt registry is full",
                    ));
                }
                Ok(())
            };
            #[cfg(target_os = "none")]
            let r = crate::arch::x86_64::interrupts::without_interrupts(&mut hold);
            #[cfg(not(target_os = "none"))]
            let r = hold();
            r
        };
        irq_insert?;
        // 8. Program the RTE masked -- the binding's first delivery is
        //    armed by `SYS_IRQ_ACK` (mask-on-arrival), and the shape is
        //    the control cap's authored record or the fixed
        //    edge/high/BSP shape verbatim. Bare-metal only: the host
        //    harness mounts no `crate::arch` ioapic -- under cfg(test)
        //    this leg compiles out (a real RTE failure maps to Denied
        //    with the binding evicted).
        #[cfg(target_os = "none")]
        {
            let shape = control_cap
                .interrupt_authored()
                .map(|authored| crate::arch::x86_64::ioapic::RteShape {
                    dest: authored.dest,
                    level: authored.level,
                    active_low: authored.active_low,
                })
                .unwrap_or(crate::arch::x86_64::ioapic::RteShape::fixed(0));
            if crate::arch::x86_64::ioapic::configure_irq_shaped(
                line,
                vector as u8,
                true,
                shape,
            )
            .is_err()
            {
                Self::unwind_irq_control_binding(line, claim);
                return Err(IrqControlError::Denied("IOAPIC route program failed"));
            }
        }
        // 9. Mint the handler -- the IrqHandler object is a singleton
        //    `Interrupt` cap for the line (type 9 reused: the
        //    singleton encoding IS the per-line handler object, so a
        //    parallel CapType would duplicate it for no invariant).
        //    READ re-arms via SYS_IRQ_ACK; GRANT lets the minter
        //    deposit the handler into a worker domain's CSpace.
        //    CDT child of the control cap's edge, authored record
        //    propagated.
        let mut minted = Capability::new(
            CapType::Interrupt,
            CapRights::READ | CapRights::GRANT,
            (u64::from(line) << 16) | u64::from(line),
        );
        if let Some(authored) = control_cap.interrupt_authored() {
            minted = minted.with_interrupt_authored(authored);
        }
        let installed = match self.insert_derived_cap(
            root_cnode.id,
            out_slot_idx,
            minted,
            control_cap.cdt_node,
            control_cap.cdt_gen,
        ) {
            Ok(cap) => cap,
            Err(err) => {
                Self::unwind_irq_control_binding(line, claim);
                return Err(IrqControlError::Denied(err));
            }
        };
        // 10. Claim-bind the minted edge to the control cap's claim
        //     when present -- the ack gate's claim leg and the
        //     claim-death sweep then reach this binding unchanged.
        if let Some((device, claim_gen)) = claim {
            if ownership::bind_cap(installed.cdt_node, installed.cdt_gen, device, claim_gen)
                .is_err()
            {
                if let Some(cnode) = self.cnode_mut(root_cnode.id) {
                    cnode.remove(out_slot_idx);
                }
                CDT.lock().revoke(installed.cdt_node);
                Self::unwind_irq_control_binding(line, claim);
                return Err(IrqControlError::Denied("IRQ claim linkage failed"));
            }
        }
        ownership::note_bound_cap_use(installed.cdt_node, installed.cdt_gen);
        // F-EXPIRQ-REV-2: record the minted handler edge on the live
        // binding -- the reap then treats a dead handler exactly like a
        // dead notification. A short second registry hold; the entry is
        // keyed on (line, claim) -- the dedupe makes that unique.
        // F-IRQ-1: IRQ-atomic stamp (same leaf lock the ISR takes bare).
        {
            let mut hold = || {
                let mut registry = crate::syscall::BOUND_INTERRUPTS.lock();
                for slot in registry.iter_mut() {
                    let ours = slot.as_ref().map_or(false, |bound| {
                        bound.msi.is_none() && bound.irq == line && bound.claim == claim
                    });
                    if ours {
                        if let Some(bound) = slot.as_mut() {
                            bound.handler = Some(installed.clone());
                        }
                        break;
                    }
                }
            };
            #[cfg(target_os = "none")]
            crate::arch::x86_64::interrupts::without_interrupts(&mut hold);
            #[cfg(not(target_os = "none"))]
            hold();
        }
        crate::serial_println!(
            "[SYSCALL] SYS_IRQ_CONTROL: vector={} line={} badge={:#x}",
            vector,
            line,
            badge
        );
        Ok(line)
    }

    /// IRQ-control unwind helper: drop the registry entry a partially
    /// minted binding left behind (line + claim identify it uniquely --
    /// the dedupe guarantees at most one entry per line) and revert the
    /// masked RTE program the door applied -- the line returns to its
    /// canonical armed-but-masked shape (`configure_irq_shaped` with
    /// `masked = true`, fixed shape) instead of staying programmed on a
    /// stale vector/shape.
    ///
    /// Orphan-CDT invariant (F-EXPIRQ-REV-5): `insert_derived_cap`
    /// cannot leave a live-but-unnamed CDT edge here -- the mint runs
    /// inside the same `CAP_SPACE` hold as every gate, so each
    /// `insert_cap_slot` failure mode is pre-gated (dead root →
    /// `slot_matches_handle`; out-of-range/occupied slot →
    /// `destination_slot_is_empty`; Interrupt caps are not
    /// registry-backed → the stale-generation tripwire never fires;
    /// the rights-shape refusals name Vm/DmaDomain/SharedFrame families
    /// only). `derive_cdt_node` itself is atomic -- a `cdt.derive`
    /// failure mints nothing. The claim-linkage leg is the only
    /// post-mint failure: it `cnode.remove`s the installed cap and
    /// `CDT.revoke`s its node before this unwind runs, so no orphan
    /// survives either.
    pub(crate) fn unwind_irq_control_binding(
        line: u16,
        claim: Option<(DeviceId, u32)>,
    ) {
        // F-IRQ-1: IRQ-atomic unwind (same leaf lock the ISR takes bare).
        {
            let mut hold = || {
                let mut registry = crate::syscall::BOUND_INTERRUPTS.lock();
                for slot in registry.iter_mut() {
                    let hit = slot.as_ref().map_or(false, |bound| {
                        bound.msi.is_none() && bound.irq == line && bound.claim == claim
                    });
                    if hit {
                        *slot = None;
                        break;
                    }
                }
            };
            #[cfg(target_os = "none")]
            crate::arch::x86_64::interrupts::without_interrupts(&mut hold);
            #[cfg(not(target_os = "none"))]
            hold();
        }
        // F-EXPIRQ-REV-5: revert the RTE the failed door programmed --
        // masked + fixed shape is the canonical unarmed state; a later
        // bind reprograms vector/shape cleanly. Bare-metal only like
        // the program leg (the host harness mounts no ioapic).
        #[cfg(target_os = "none")]
        {
            // F-SD-6 (corr-w25-space-doors): the RTE revert result was
            // discarded -- a failed revert leaves the vector armed
            // behind a refused bind, so record it like the sibling
            // unwind arms do.
            if let Err(err) = crate::arch::x86_64::ioapic::configure_irq_shaped(
                line,
                (line + 32) as u8,
                true,
                crate::arch::x86_64::ioapic::RteShape::fixed(0),
            ) {
                crate::serial_println!(
                    "[CAP] irq unwind residue: rte revert {err} at line={line}"
                );
            }
        }
    }

    /// A-36-2 (ABI row 77, `SYS_INTERRUPT_MSI_BIND`): the mint door --
    /// `(device_handle, table_index, notification, badge, out_slot)` →
    /// a lazy per-vector singleton `Interrupt` cap installed in the
    /// caller's `out_slot`, bound to an authored remappable IRTE.
    ///
    /// Authority is the `device_cfg` shape verbatim: handle CDT
    /// liveness, then `binding_of`/`owner_of` -- the caller's root must
    /// own the claim generation the handle is bound to. The typed
    /// refusal matrix (`MsiBindError`) keeps "IR unarmed", "band
    /// exhausted", "unclaimed/foreign device", and "cap kind absent"
    /// distinct -- and the door NEVER substitutes a compat-format
    /// message for a refused remappable route (P36-R3).
    ///
    /// On success the caller publishes `{message_addr, message_data}`
    /// into the device's MSI/MSI-X entry (DQ-36-7: that write-back is
    /// the delivery stretch -- the bound notification observes whatever
    /// the hardware actually delivers). The minted cap is a CDT child
    /// of the handle's edge + claim-bound via `ownership::bind_cap`, so
    /// `irq_ack_allowed`, the dead-notification reap, and the
    /// claim-death sweep all reach it unchanged.
    #[cfg(any(feature = "virtio", test))]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn interrupt_msi_bind(
        &mut self,
        root_cnode: ObjectHandle,
        device_cptr: u64,
        table_index: u64,
        notification_cptr: u64,
        badge: u64,
        out_slot: u64,
    ) -> Result<MsiBindOutcome, MsiBindError> {
        if table_index > 0x7FF {
            return Err(MsiBindError::Invalid(
                "MSI-X table index exceeds the 11-bit bound",
            ));
        }
        let table_index = table_index as u16;
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(MsiBindError::CapPlumbing("CSpace root is dead or recycled"));
        }
        let cap = self
            .lookup_slot_cap(root_cnode.id, device_cptr)
            .ok_or(MsiBindError::CapPlumbing("MSI bind cap not found"))?;
        if cap.cap_type != CapType::VirtioDevice {
            return Err(MsiBindError::CapPlumbing(
                "MSI bind cap is not a device handle",
            ));
        }
        if !cap.has_right(CapRights::WRITE) {
            return Err(MsiBindError::CapPlumbing("MSI bind cap missing WRITE"));
        }
        if cap.cdt_node == CDT_NODE_NONE || !CDT.lock().is_valid_at(cap.cdt_node, cap.cdt_gen) {
            return Err(MsiBindError::CapPlumbing("MSI bind cap is dead"));
        }
        // Owner match (the device_cfg gate): the cap's bound claim must
        // name THIS device, be live, and be owned by the caller's root.
        if !virtio_handle_names_live_entry(&cap) {
            return Err(MsiBindError::CapPlumbing(
                "MSI bind handle is stale (slot reused)",
            ));
        }
        let (device, bound_gen) = ownership::binding_of(cap.cdt_node, cap.cdt_gen)
            .ok_or(MsiBindError::CapPlumbing("MSI bind cap is not claim-bound"))?;
        let caller_packed = ownership::pack_owner_root(root_cnode.id, root_cnode.generation);
        match ownership::owner_of(&device) {
            Some((live_gen, owner)) if live_gen == bound_gen && owner == caller_packed => {}
            _ => {
                return Err(MsiBindError::CapPlumbing(
                    "caller does not own the claim generation",
                ));
            }
        }
        let bdf = if cap.object_ref & CLAIM_HANDLE_TAG != 0 {
            match decode_claim_target(cap.object_ref & !CLAIM_HANDLE_TAG)
                .map_err(|_| MsiBindError::Invalid("MSI bind handle encodes no claim target"))?
            {
                ClaimTarget::Device(DeviceId::Pci(pci_bdf)) => crate::pci::device::Bdf {
                    segment: pci_bdf.segment(),
                    bus: pci_bdf.bus(),
                    device: pci_bdf.device(),
                    function: pci_bdf.function(),
                },
                _ => {
                    return Err(MsiBindError::Invalid(
                        "MSI bind handle resolves a non-PCI target",
                    ));
                }
            }
        } else {
            match crate::virtio::handoff::with_entry(cap.object_ref, |e| (e.active, e.bdf)) {
                Some((true, bdf)) => bdf,
                Some((false, _)) => return Err(MsiBindError::Unknown),
                None => {
                    return Err(MsiBindError::CapPlumbing(
                        "MSI bind handle names no handoff entry",
                    ));
                }
            }
        };

        // Cap-kind check (kind-level, not per-index): the claim's device
        // record must declare an MSI or MSI-X interrupt source
        // somewhere -- on its PM-2 link or in the §1.2 resource list. An
        // INTx-only record is `KindAbsent`, never a silent INTx bind.
        // A synthetic primary (the DMAR join's unverified `PciMsi{bdf,0}`
        // placeholder) declares nothing -- only real evidence counts
        // (plat-wire): a non-synthetic declaration the record's
        // `msi_capability` evidence names -- a primary graduated by the
        // MSI author pass or a witness-carrying `irq_sources` entry --
        // and only when that stamp came from a completed walk
        // (`list_malformed` evidence is refused wholesale: a broken
        // walk's kind-absent claim is unproven -- plat-wire-r1-corr).
        let declares_msi = claim_inventory_tree()
            .and_then(|tree| tree.device(&device))
            .map(|record| {
                let evidence = record.resources().msi_capability();
                (!record.interrupt_source_synthetic()
                    && matches!(
                        record.interrupt_source(),
                        InterruptSource::PciMsi { .. } | InterruptSource::PciMsiX { .. }
                    )
                    && evidence
                        .map(|ev| {
                            !ev.list_malformed
                                && msi_evidence_covers(record.id(), record.interrupt_source(), ev)
                        })
                        .unwrap_or(false))
                    || record
                        .resources()
                        .irq_sources()
                        .any(|entry| {
                            !entry.synthetic()
                                && matches!(
                                    entry.source(),
                                    InterruptSource::PciMsi { .. }
                                        | InterruptSource::PciMsiX { .. }
                                )
                                && evidence
                                    .map(|ev| {
                                        !ev.list_malformed
                                            && msi_evidence_covers(
                                                record.id(),
                                                entry.source(),
                                                ev,
                                            )
                                    })
                                    .unwrap_or(false)
                        })
            })
            .unwrap_or(false);
        if !declares_msi {
            return Err(MsiBindError::KindAbsent);
        }
        // w25-fix-pci-config (F-PCI-6): the 11-bit ceiling above is the
        // ABI namespace bound, not the FUNCTION's own bound -- a bind
        // past the declared MSI/MSI-X vector count mints a real IRTE
        // and a reserved-band vector for an interrupt the device can
        // never raise. The record's `msi_capability` evidence names
        // each observed cap-header offset; read the declared count
        // through the door's bounded ECAM read at that offset (MSI:
        // message-control MMC field dword[19:17] -> 1<<n messages;
        // MSI-X: message-control table size dword[26:16] + 1) and
        // refuse an index outside every covering declaration's count.
        // An unreadable control dword makes the declared count
        // unproven -- fail closed, never guess.
        let declared_limit = claim_inventory_tree()
            .and_then(|tree| tree.device(&device))
            .and_then(|record| record.resources().msi_capability())
            .filter(|evidence| !evidence.list_malformed)
            .map(|evidence| {
                let msi_count = evidence
                    .msi_offset
                    .and_then(|offset| {
                        crate::pci::ecam::door_cfg_read(bdf, u16::from(offset)).ok()
                    })
                    .map(|dword| 1u16 << ((dword >> 17) & 0x7))
                    .unwrap_or(0);
                let msix_count = evidence
                    .msix_offset
                    .and_then(|offset| {
                        crate::pci::ecam::door_cfg_read(bdf, u16::from(offset)).ok()
                    })
                    .map(|dword| ((dword >> 16) & 0x7FF) as u16 + 1)
                    .unwrap_or(0);
                msi_count.max(msix_count)
            });
        match declared_limit {
            Some(limit) if table_index < limit => {}
            _ => {
                return Err(MsiBindError::Invalid(
                    "MSI table index exceeds the function's declared vector count",
                ));
            }
        }

        let notification_cap = self
            .lookup_slot_cap(root_cnode.id, notification_cptr)
            .ok_or(MsiBindError::CapPlumbing("MSI bind notification not found"))?;
        if notification_cap.cap_type != CapType::Notification
            || !notification_cap.has_right(CapRights::WRITE)
        {
            return Err(MsiBindError::CapPlumbing(
                "MSI bind notification is not a writable Notification cap",
            ));
        }
        if !self.cap_usable(&notification_cap) {
            return Err(MsiBindError::CapPlumbing("MSI bind notification is dead"));
        }
        let out_slot = usize::try_from(out_slot)
            .map_err(|_| MsiBindError::Invalid("MSI bind destination slot does not fit"))?;
        self.destination_slot_is_empty(root_cnode.id, out_slot)
            .map_err(MsiBindError::Invalid)?;

        // Without the program surface no unit can arm IR -- every bind
        // is IR-absent (the door's argument checks above stay live so
        // the refusal matrix is identical across profiles).
        #[cfg(not(any(feature = "iommu-program", test)))]
        return Err(MsiBindError::IrAbsent);
        #[cfg(any(feature = "iommu-program", test))]
        {
            // DQ-36-5(a): one reserved-band vector per minted binding --
            // allocate before the route so a refused band leaves no
            // half-published state.
            let vector = crate::syscall::msi_vector_alloc().ok_or(MsiBindError::BandExhausted)?;
            let claim_key = (device, bound_gen);
            // F-IRQ-1: IRQ-atomic consult (same leaf lock the ISR takes
            // bare); the vector free stays outside the hold as before.
            let (duplicate, room) = {
                let mut hold = || {
                    let registry = crate::syscall::BOUND_INTERRUPTS.lock();
                    // Dedupe on (claim, table_index): a second mint of the
                    // same MSI/MSI-X entry under the same claim refuses
                    // rather than aliasing two vectors to one table slot.
                    let duplicate = registry.iter().flatten().any(|bound| {
                        bound.claim == Some(claim_key)
                            && bound
                                .msi
                                .map_or(false, |route| route.table_index == table_index)
                    });
                    let room = registry.iter().any(Option::is_none);
                    (duplicate, room)
                };
                #[cfg(target_os = "none")]
                let r = crate::arch::x86_64::interrupts::without_interrupts(&mut hold);
                #[cfg(not(target_os = "none"))]
                let r = hold();
                r
            };
            if duplicate || !room {
                crate::syscall::msi_vector_free(vector);
                return Err(if duplicate {
                    MsiBindError::Invalid(
                        "MSI table index is already bound under this claim",
                    )
                } else {
                    MsiBindError::BandExhausted
                });
            }
            let route = match crate::iommu::msi_bind_route(
                bdf,
                vector as u8,
                0, // physical destination = BSP (the fixture's only cpu)
                table_index,
            ) {
                Ok(route) => route,
                Err(err) => {
                    crate::syscall::msi_vector_free(vector);
                    return Err(match err {
                        crate::iommu::IommuError::CapacityFull => MsiBindError::BandExhausted,
                        _ => MsiBindError::IrAbsent,
                    });
                }
            };
            // F-IRQ-1: the dedupe recheck + insert runs IRQ-atomic
            // (same leaf lock the ISR takes bare); the route/vector
            // teardown still runs after the hold drops.
            let msi_insert = {
                let mut hold = || -> Result<(), MsiBindError> {
                    let mut registry = crate::syscall::BOUND_INTERRUPTS.lock();
                    // m-36-1: re-check the (claim, table_index) dedupe inside
                    // the insert hold -- the pre-route check is not atomic
                    // with this insert, so a racing bind on the same index
                    // may have minted in between. Refuse the late insert
                    // rather than alias two vectors to one table slot.
                    let duplicate = registry.iter().flatten().any(|bound| {
                        bound.claim == Some(claim_key)
                            && bound
                                .msi
                                .map_or(false, |route| route.table_index == table_index)
                    });
                    if duplicate {
                        return Err(MsiBindError::Invalid(
                            "MSI table index is already bound under this claim",
                        ));
                    }
                    let mut placed = false;
                    for slot in registry.iter_mut() {
                        if slot.is_none() {
                            *slot = Some(crate::syscall::BoundInterrupt {
                                irq: vector,
                                notification: notification_cap.clone(),
                                badge,
                                claim: Some(claim_key),
                                msi: Some(route),
                                // F-EXPIRQ-REV-2: in-flight mint window --
                                // the handler edge lands after the mint
                                // below; a failed door unwinds the entry.
                                handler: None,
                            });
                            placed = true;
                            break;
                        }
                    }
                    if !placed {
                        return Err(MsiBindError::BandExhausted);
                    }
                    Ok(())
                };
                #[cfg(target_os = "none")]
                let r = crate::arch::x86_64::interrupts::without_interrupts(&mut hold);
                #[cfg(not(target_os = "none"))]
                let r = hold();
                r
            };
            if let Err(err) = msi_insert {
                // F-SD-6 (corr-w25-space-doors): the route-release
                // result was discarded -- a missed release leaves the
                // IRTE armed behind a refused bind, so record it like
                // the sibling unwind arms do.
                if !crate::iommu::release_msi_route(&route) {
                    crate::serial_println!(
                        "[CAP] msi unwind residue: route release miss at vector={vector}"
                    );
                }
                crate::syscall::msi_vector_free(vector);
                return Err(err);
            }
            // Mint: singleton encoding `(v << 16) | v` -- the cap IS the
            // vector, so `irq_ack_allowed` and the singleton rule apply
            // verbatim. Re-aim (least-privilege): bound-on-mint → READ.
            let minted = Capability::new(
                CapType::Interrupt,
                CapRights::READ,
                (u64::from(vector) << 16) | u64::from(vector),
            );
            let installed = match self.insert_derived_cap(
                root_cnode.id,
                out_slot,
                minted,
                cap.cdt_node,
                cap.cdt_gen,
            ) {
                Ok(cap) => cap,
                Err(err) => {
                    Self::unwind_msi_route(vector, claim_key);
                    if !crate::iommu::release_msi_route(&route) {
                        crate::serial_println!(
                            "[CAP] msi unwind residue: route release miss at vector={vector}"
                        );
                    }
                    crate::syscall::msi_vector_free(vector);
                    return Err(MsiBindError::CapPlumbing(err));
                }
            };
            // Claim-bind the minted edge so the ack gate and the
            // claim-death sweep treat it as claim-owned.
            if ownership::bind_cap(installed.cdt_node, installed.cdt_gen, device, bound_gen)
                .is_err()
            {
                if let Some(cnode) = self.cnode_mut(root_cnode.id) {
                    cnode.remove(out_slot);
                }
                CDT.lock().revoke(installed.cdt_node);
                Self::unwind_msi_route(vector, claim_key);
                if !crate::iommu::release_msi_route(&route) {
                    crate::serial_println!(
                        "[CAP] msi unwind residue: route release miss at vector={vector}"
                    );
                }
                crate::syscall::msi_vector_free(vector);
                return Err(MsiBindError::CapPlumbing("MSI bind claim linkage failed"));
            }
            ownership::note_bound_cap_use(installed.cdt_node, installed.cdt_gen);
            // F-EXPIRQ-REV-2: record the minted handler edge on the
            // live binding -- keyed on (claim, table_index) like the
            // dedupe, under a short second registry hold.
            // F-IRQ-1: IRQ-atomic stamp (same leaf lock the ISR takes
            // bare).
            {
                let mut hold = || {
                    let mut registry = crate::syscall::BOUND_INTERRUPTS.lock();
                    for slot in registry.iter_mut() {
                        let ours = slot.as_ref().map_or(false, |bound| {
                            bound.claim == Some(claim_key)
                                && bound
                                    .msi
                                    .map_or(false, |r| r.table_index == table_index)
                        });
                        if ours {
                            if let Some(bound) = slot.as_mut() {
                                bound.handler = Some(installed.clone());
                            }
                            break;
                        }
                    }
                };
                #[cfg(target_os = "none")]
                crate::arch::x86_64::interrupts::without_interrupts(&mut hold);
                #[cfg(not(target_os = "none"))]
                hold();
            }
            crate::serial_println!(
                "[SYSCALL] SYS_INTERRUPT_MSI_BIND: bdf={} index={} irte={} vector={:#x} addr={:#x}",
                bdf,
                table_index,
                route.irte_index,
                vector,
                crate::iommu::intel_encoding::encode_remappable_msi_address(
                    route.irte_index as u16,
                    false,
                )
            );
            Ok(MsiBindOutcome {
                message_addr: crate::iommu::intel_encoding::encode_remappable_msi_address(
                    route.irte_index as u16,
                    false,
                ),
                message_data: crate::iommu::intel_encoding::VTD_IR_MSI_DATA,
                irte_index: route.irte_index,
                vector,
            })
        }
    }

    /// MSI-bind unwind helper: drop the registry entry a partially
    /// minted route left behind (claim + vector identify it uniquely).
    #[cfg(any(feature = "virtio", test))]
    fn unwind_msi_route(
        vector: u16,
        claim_key: (DeviceId, u32),
    ) {
        // F-IRQ-1: IRQ-atomic unwind (same leaf lock the ISR takes bare).
        let mut hold = || {
            let mut registry = crate::syscall::BOUND_INTERRUPTS.lock();
            for slot in registry.iter_mut() {
                let hit = slot.as_ref().map_or(false, |bound| {
                    bound.irq == vector && bound.claim == Some(claim_key)
                });
                if hit {
                    *slot = None;
                    break;
                }
            }
        };
        #[cfg(target_os = "none")]
        crate::arch::x86_64::interrupts::without_interrupts(&mut hold);
        #[cfg(not(target_os = "none"))]
        hold();
    }

    /// Non-virtio profiles mint no claim handles -- the MSI door cannot
    /// resolve, fail-closed on the plumbing band (same polarity as
    /// `device_cfg`).
    #[cfg(not(any(feature = "virtio", test)))]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn interrupt_msi_bind(
        &mut self,
        _root_cnode: ObjectHandle,
        _device_cptr: u64,
        _table_index: u64,
        _notification_cptr: u64,
        _badge: u64,
        _out_slot: u64,
    ) -> Result<MsiBindOutcome, MsiBindError> {
        Err(MsiBindError::CapPlumbing(
            "MSI bind door needs the PCI/virtio profile",
        ))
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

    pub(crate) fn sharedframe_object(&self, id: u64) -> Option<&SharedFrameObject> {
        Self::get_object(&self.shared_frames, id)
    }

    pub(crate) fn sharedframe_object_mut(&mut self, id: u64) -> Option<&mut SharedFrameObject> {
        Self::get_object_mut(&mut self.shared_frames, id)
    }

    /// A-D1-1: the generation-exact owner stamp the IPC transfer rule
    /// reads (mirrors `frame_owner_cspace_root`).
    pub(crate) fn sharedframe_owner_cspace_root(&self, id: u64) -> Option<ObjectHandle> {
        Self::get_object(&self.shared_frames, id).map(|sf| sf.owner_cspace_root())
    }

    pub(crate) fn frame_object(&self, id: u64) -> Option<&FrameObject> {
        Self::get_object(&self.frames, id)
    }

    /// Generation-exact frame consult -- resolves the full handle so a
    /// recycled slot can never mint a stale frame's phys base.
    pub(crate) fn frame_object_at(&self, handle: ObjectHandle) -> Option<&FrameObject> {
        if !self.slot_matches_handle(CapType::Frame, handle) {
            return None;
        }
        self.frame_object(handle.id)
    }

    pub(crate) fn frame_object_mut(&mut self, id: u64) -> Option<&mut FrameObject> {
        Self::get_object_mut(&mut self.frames, id)
    }

    /// §9.4/§9.8.5: every Vm-family op revalidates the resolved cap's CDT
    /// node at entry -- `lookup_slot_cap` does not check validity.
    fn require_valid_cdt(cap: &Capability) -> Result<(), VmmError> {
        if cap.cdt_node == CDT_NODE_NONE || !CDT.lock().is_valid_at(cap.cdt_node, cap.cdt_gen) {
            return Err(VmmError::CdtInvalid);
        }
        Ok(())
    }

    /// The §1.4/A1-D1 authority predicate for `SYS_VM_CREATE`, re-pointed
    /// to the R0.8 §6 `Authority` cap (R0_E1 row 50): a type-18 cap whose
    /// `object_ref` grant class is `VM_HOSTING`, carrying `WRITE`, with a
    /// valid CDT node. Issuance is claim-only (§6 issuance exclusivity);
    /// generation-exactness is the CDT -- the claim's anchor-revoke
    /// cascade kills stale authority caps (§2.5/§4.2), so no separate
    /// live-registry check exists. The retired tagged-`VirtioDevice`
    /// overload (`VM_AUTHORITY_TAG`) is rejected here by construction --
    /// it is not `CapType::Authority`.
    fn lookup_vm_authority(
        &self,
        root_cnode_id: u64,
        authority_cptr: u64,
    ) -> Result<Capability, VmmError> {
        let cap = self
            .lookup_slot_cap(root_cnode_id, authority_cptr)
            .ok_or(VmmError::NoAuthority)?;
        if cap.cap_type != CapType::Authority
            || cap.object_ref != AuthorityGrantClass::VmHosting.as_u8() as u64
        {
            return Err(VmmError::NoAuthority);
        }
        if !cap.has_right(CapRights::WRITE) {
            return Err(VmmError::CapSpace(
                "virtualization authority cap missing WRITE right",
            ));
        }
        Self::require_valid_cdt(&cap)?;
        Ok(cap)
    }

    /// TEST-ONLY issuance: install an `Authority` cap of `grant_class`
    /// into `(dest_cnode, dest_slot)` -- the host-test seam for R0.8 §6
    /// authority delivery. Production authority caps are born ONLY inside
    /// `SYS_DEVICE_CLAIM` (§6 issuance exclusivity); this helper lets the
    /// r01a-host suite stage the same cap shape (`type 18`, fixed `R|W`,
    /// grant-class `object_ref`, CDT root via `insert_cap_slot` so
    /// derived `Vm` caps hang under it -- §1.4/§9.8) without standing up
    /// the claim/inventory machinery. Never compiled outside tests.
    #[cfg(test)]
    pub fn test_install_authority_cap(
        &mut self,
        root_cnode: ObjectHandle,
        dest_cnode_cptr: u64,
        dest_slot: usize,
        grant_class: AuthorityGrantClass,
    ) -> Result<(), VmmError> {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(VmmError::CapSpace("CSpace root is dead or recycled"));
        }
        let root_cnode_id = root_cnode.id;
        let dest_cnode_cap = self
            .resolve_dest_cnode(root_cnode_id, dest_cnode_cptr)
            .map_err(VmmError::CapSpace)?;
        self.destination_slot_is_empty(dest_cnode_cap.object_ref, dest_slot)
            .map_err(VmmError::CapSpace)?;
        let cap = Capability::new(
            CapType::Authority,
            CapRights::RW,
            grant_class.as_u8() as u64,
        );
        self.insert_cap_slot(dest_cnode_cap.object_ref, dest_slot, cap)
            .map_err(VmmError::CapSpace)
    }

    /// `SYS_VM_CREATE` -- §2.1 `Vm::create` behind the §1.4 authority gate
    /// (R0.8 §6 `Authority(VM_HOSTING)` cap -- R0_E1 row 50).
    ///
    /// `backend`/`vm_state`/`gmem_state` come from `vm::probe_backend` +
    /// `vm::provision_*` (caller probed first -- a probe failure creates
    /// nothing). Atomic under `CAP_SPACE`: every fallible check runs
    /// before any registry/CDT/slot mutation; a mid-create failure rolls
    /// the registry slots back. §6's mint-once is the claim's single-shot
    /// issuance -- the cap authorizes the verb while held, the
    /// anchor-revoke cascade is the kill path, and §1.1's
    /// one-`Vm`-per-instance is enforced as at most one live `Vm` per
    /// grant identity (`AuthorityConsumed`). Returns the bound backend
    /// kind (`RAX` out).
    pub(crate) fn vm_create(
        &mut self,
        root_cnode: ObjectHandle,
        authority_cptr: u64,
        dest_cnode_cptr: u64,
        dest_slot: usize,
        backend: VmmBackend,
        vm_state: VmBackendState,
        gmem_state: GmemBackendState,
    ) -> Result<u64, VmmError> {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(VmmError::CapSpace("CSpace root is dead or recycled"));
        }
        let root_cnode_id = root_cnode.id;
        let authority_cap = self.lookup_vm_authority(root_cnode_id, authority_cptr)?;
        // §1.1 one-`Vm`-per-instance: the packed `(cdt_node, cdt_gen)`
        // is the grant's generation-exact identity -- a second live `Vm`
        // under the same grant is refused. A destroyed `Vm` frees the
        // budget (the grant itself stays claim-scoped, not consumed).
        let authority_ref =
            ((authority_cap.cdt_node as u64) << 32) | authority_cap.cdt_gen as u64;
        if self.vms.iter().any(|slot| {
            slot.object
                .as_ref()
                .is_some_and(|vm| vm.authority_ref == authority_ref)
        }) {
            return Err(VmmError::AuthorityConsumed);
        }
        let dest_cnode_cap = self
            .resolve_dest_cnode(root_cnode_id, dest_cnode_cptr)
            .map_err(VmmError::CapSpace)?;
        self.destination_slot_is_empty(dest_cnode_cap.object_ref, dest_slot)
            .map_err(VmmError::CapSpace)?;

        let mut gmem_id = 0u64;
        let mut vm_id = 0u64;
        let created = (|| {
            let gmem_handle = self.alloc_gmem(GuestMemoryObject {
                vm_id: 0, // patched below
                mappings: heapless::Vec::new(),
                flush_cpu_mask: AtomicU64::new(0),
                backend_state: gmem_state,
            })?;
            gmem_id = gmem_handle.id;
            let vm_handle = self.alloc_vm(VmObject {
                #[cfg(feature = "guest-apic-bus")]
                guest_apic: spin::Mutex::new(crate::guest_apic::Bus::new()),
                backend,
                lifecycle: VmLifecycle::Created,
                vcpu_table: [None; vm::MAX_VCPUS_PER_VM],
                gmem_id,
                run_cpu_mask: AtomicU64::new(0),
                authority_ref,
                irq_injection: vm::IrqInjectionState::default(),
                boot_generation: 0,
                msr_intercepts: heapless::Vec::new(),
                io_intercepts: heapless::Vec::new(),
                backend_state: vm_state,
            })?;
            vm_id = vm_handle.id;
            if let Some(gmem) = Self::get_object_mut(&mut self.gmems, gmem_id) {
                gmem.vm_id = vm_id;
            }
            // §1.4: the Vm cap is a CDT child of the authority cap's
            // node -- revoking the claim's anchor cascade-kills every Vm
            // it produced (§2.5 generation-exactness as CDT validity).
            let (cdt_node, cdt_gen) =
                Self::derive_cdt_node(authority_cap.cdt_node, authority_cap.cdt_gen)
                    .map_err(VmmError::CapSpace)?;
            // The `Authority` cap's rights are fixed `R|W` -- the verb
            // gate, never a delegation ceiling (non-delegable, §6), so
            // A-19-4 masking is degenerate: the Vm cap carries the family
            // mask (R0_E1 row 14 `R|W|G|V`). Masking by the fixed `R|W`
            // would strand `SYS_VM_DERIVE_GMEM` (row 59 needs `GRANT`).
            let mut vm_cap = Capability::for_object(
                CapType::Vm,
                CapType::Vm.family_mask(),
                vm_handle,
            );
            vm_cap.cdt_node = cdt_node;
            vm_cap.cdt_gen = cdt_gen;
            if let Err(err) = self
                .insert_cap_slot(dest_cnode_cap.object_ref, dest_slot, vm_cap)
                .map_err(VmmError::CapSpace)
            {
                // F-CLR-REV-1: the derived edge is the caller's to
                // release -- the registry rollback below frees objects,
                // never CDT nodes.
                CDT.lock().revoke(cdt_node);
                return Err(err);
            }
            Ok(backend.as_u64())
        })();

        if created.is_err() {
            // Fail-closed atomicity: no half-created object -- registry
            // entries roll back (their Drop frees provisioned pages).
            if gmem_id != 0 {
                self.gmems[(gmem_id - 1) as usize].object = None;
            }
            if vm_id != 0 {
                self.vms[(vm_id - 1) as usize].object = None;
            }
        }
        created
    }

    /// R0.6 §2.3 creation-authority predicate, re-pointed to R0.8 §6
    /// (R0_E1 row 60): the source cap is either an `Authority` cap
    /// (type 18) whose `object_ref` grant class is `DEVICE_DMA` or
    /// `VM_HOSTING`, or a `Vm` cap -- each carrying `WRITE` with a valid
    /// CDT node. A `VirtioDevice` cap is a pure device handle and is
    /// never creation authority (the retired `VM_AUTHORITY_TAG` overload
    /// no longer exists).
    fn lookup_dma_creation_authority(
        &self,
        root_cnode_id: u64,
        authority_cptr: u64,
    ) -> Result<Capability, DmaDomainError> {
        let cap = self
            .lookup_slot_cap(root_cnode_id, authority_cptr)
            .ok_or(DmaDomainError::NoAuthority)?;
        let grant_class =
            u8::try_from(cap.object_ref).ok().and_then(AuthorityGrantClass::from_u8);
        let valid_type = cap.cap_type == CapType::Vm
            || (cap.cap_type == CapType::Authority
                && matches!(
                    grant_class,
                    Some(AuthorityGrantClass::DeviceDma | AuthorityGrantClass::VmHosting)
                ));
        if !valid_type || !cap.has_right(CapRights::WRITE) {
            return Err(DmaDomainError::NoAuthority);
        }
        if cap.cdt_node == CDT_NODE_NONE || !CDT.lock().is_valid_at(cap.cdt_node, cap.cdt_gen) {
            return Err(DmaDomainError::CdtInvalid);
        }
        Ok(cap)
    }

    /// `SYS_DMA_DOMAIN_CREATE` -- R0.6 §2.3 + R0.8 §6 (R0_E1 row 60):
    /// create a `DmaDomain` cap as a CDT child of an `Authority` cap
    /// (`DEVICE_DMA` or `VM_HOSTING` grant class) or a `Vm` cap, each
    /// carrying `WRITE`. Under an `Authority` source the new cap carries
    /// the family mask (its fixed `R|W` is a verb gate, not a delegation
    /// ceiling -- same reasoning as `vm_create`); under a `Vm` source the
    /// rights stay masked against the authority's (A-19-4). `EXECUTE` is
    /// rejected by the insert funnel. Creation is bounded by the
    /// `DmaDomain` registry capacity (fail-closed `CapacityFull`).
    pub(crate) fn dma_domain_create(
        &mut self,
        root_cnode: ObjectHandle,
        authority_cptr: u64,
        dest_cnode_cptr: u64,
        dest_slot: usize,
    ) -> Result<u64, DmaDomainError> {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(DmaDomainError::CapSpace("CSpace root is dead or recycled"));
        }
        let root_cnode_id = root_cnode.id;
        let authority_cap = self.lookup_dma_creation_authority(root_cnode_id, authority_cptr)?;
        let dest_cnode_cap = self
            .resolve_dest_cnode(root_cnode_id, dest_cnode_cptr)
            .map_err(DmaDomainError::CapSpace)?;
        self.destination_slot_is_empty(dest_cnode_cap.object_ref, dest_slot)
            .map_err(DmaDomainError::CapSpace)?;

        let domain_handle = self.alloc_dma_domain()?;
        // R0.8 §4 / Phase 24.5c: a creation authority carrying a claim
        // binding (a delivered `DEVICE_DMA`/`VM_HOSTING` cap, or a bound
        // device handle) links this domain's containment to that claim --
        // the revoke-cleanup resolution consults it. `None` when the
        // authority is unbound (today's VMM-path grants).
        if let Some((device, claim_gen)) =
            ownership::binding_of(authority_cap.cdt_node, authority_cap.cdt_gen)
        {
            if let Some(domain) = self.dma_domain_object_mut(domain_handle.id) {
                domain.claim_binding = Some((device, claim_gen));
            }
        }
        // F-4: every post-allocation failure rolls the registry slot back --
        // mirrors `vm_create`; the orphan sweep is the backstop, not a
        // substitute for deterministic rollback.
        let (cdt_node, cdt_gen) =
            match Self::derive_cdt_node(authority_cap.cdt_node, authority_cap.cdt_gen) {
                Ok(pair) => pair,
                Err(_) => {
                    self.dma_domains[(domain_handle.id - 1) as usize].object = None;
                    return Err(DmaDomainError::CapSpace("failed to derive CDT node"));
                }
            };
        // A-19-4 (§3.8, F-5): the first DmaDomain cap never exceeds the
        // creation authority's rights -- a WRITE-only grant produces a
        // non-delegable domain. An `Authority` cap's rights are fixed
        // `R|W` at issuance (the verb gate, §6) and can never be
        // rights-reduced, so the mask is degenerate there and the domain
        // cap takes the family mask directly.
        let domain_rights = if authority_cap.cap_type == CapType::Authority {
            CapType::DmaDomain.family_mask()
        } else {
            created_cap_rights(CapType::DmaDomain, authority_cap.rights)
        };
        let mut domain_cap = Capability::for_object(
            CapType::DmaDomain,
            domain_rights,
            domain_handle,
        );
        domain_cap.cdt_node = cdt_node;
        domain_cap.cdt_gen = cdt_gen;
        if let Err(err) = self
            .insert_cap_slot(dest_cnode_cap.object_ref, dest_slot, domain_cap)
            .map_err(DmaDomainError::CapSpace)
        {
            // F-CLR-REV-1: release the derived edge before the registry
            // rollback -- the object free never reaches CDT nodes.
            CDT.lock().revoke(cdt_node);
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
        root_cnode: ObjectHandle,
        domain_cptr: u64,
        frame_cptr: u64,
        iova: u64,
        len: u64,
        perms: u8,
    ) -> Result<(), DmaDomainError> {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(DmaDomainError::CapSpace("CSpace root is dead or recycled"));
        }
        let root_cnode_id = root_cnode.id;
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

        // F-PC-REV-2 (corr-w25-fix-pmm-cdt-rev): the domain borrow and
        // the frame borrow cannot coexist (both go through `&mut
        // self`), so the map now runs in two phases -- every fallible
        // domain check under a first borrow, then the frame retain,
        // then the row commit under a re-acquired domain borrow. No
        // committed row can exist without retention: a retain Err
        // leaves before any push, and the (unreachable-in-practice,
        // `&mut self` admits no interleaving mutation) post-retain
        // Err arms unwind the increment so neither ledger lies.
        let claim_binding = {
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

            // F-IOMMU-1-3 (audit-iommu-1): this door is bookkeeping-only -- it
            // mints a `DmaDomainObject.mappings` claim record but installs
            // no translation. On a domain bound to a hardware IOMMU DID
            // (`iommu_domain.is_some()` -- stamped by
            // `dma_domain_attach_device` after the hardware program
            // succeeds, and never cleared) the two ledgers diverge by
            // construction: this record could double-claim an IOVA the
            // manager's `DmaDomain.mappings` already translates, and Ok
            // would be a silent-success lie. Refuse the bound case; unbound
            // domains keep the claim-ledger semantics the lifecycle/orphan
            // machinery is built on. Unmap stays unrestricted -- draining a
            // stale claim record is subtractive bookkeeping, never a live
            // translation install.
            if domain.iommu_domain.is_some() {
                return Err(DmaDomainError::InvalidState(
                    "DmaDomain bound to a hardware IOMMU domain -- bookkeeping map refused",
                ));
            }

            // R0.8 §4 / Phase 24.5c: a domain created under a claim's bound
            // authority carries the claim's identity -- a successful map is
            // delivered-cap use, the `Bound → Active` edge.
            let claim_binding = domain.claim_binding;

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

            claim_binding
        };

        // Retain the frame BEFORE the row commits -- a frame-miss Err
        // here strands only the would-be increment, never a committed
        // mapping row (F-PC-REV-2).
        let frame = self
            .frame_object_mut(frame_cap.object_ref)
            .ok_or(DmaDomainError::CapSpace("Frame object missing"))?;
        // F-CS-3: saturate, never wrap -- the pinned invariant is that
        // every increment site saturates the same way, so no path can
        // wrap a live count to 0 in one step (a wrapping_add at MAX
        // would instantly unpin a live frame) or mask a double-unmap.
        // Saturation is NOT fail-closed: increments past u32::MAX are
        // dropped, so the stored count under-counts the true refs and
        // `saturating_sub` unwinds honestly (MAX -> MAX-1 -> ... -> 0),
        // reaching 0 EARLY while true references remain -- premature
        // release, the fail-open direction. Unreachable in practice
        // (>2^32 live refs to one frame); the only defended property
        // is never-wrap-in-one-step.
        frame.dma_ref_count = frame.dma_ref_count.saturating_add(1);

        let domain = match self.dma_domain_object_mut(domain_id) {
            Some(domain) => domain,
            None => {
                // Unreachable in practice -- `&mut self` admits no
                // interleaving mutation -- but the retain must not
                // strand if the resolve ever fails.
                if let Some(frame) = self.frame_object_mut(frame_cap.object_ref) {
                    Self::dma_ref_dec(frame, "dma_domain_map_retain_unwind");
                }
                return Err(DmaDomainError::CapSpace("DmaDomain object missing"));
            }
        };
        if domain.mappings.is_full() {
            // Same: unreachable after the phase-1 check; still, the
            // retain is unwound so no phantom reference is stranded.
            if let Some(frame) = self.frame_object_mut(frame_cap.object_ref) {
                Self::dma_ref_dec(frame, "dma_domain_map_retain_unwind");
            }
            return Err(DmaDomainError::RegistryFull("DmaDomain mapping table"));
        }

        let mapping = crate::dma_domain::DmaMapping {
            iova,
            frame_ref: frame_cap.object_ref,
            len,
            perms,
        };
        let committed = domain.mappings.push(mapping);
        if committed.is_err() {
            if let Some(frame) = self.frame_object_mut(frame_cap.object_ref) {
                Self::dma_ref_dec(frame, "dma_domain_map_retain_unwind");
            }
            return Err(DmaDomainError::RegistryFull("DmaDomain mapping table"));
        }
        if domain.lifecycle == crate::dma_domain::DmaDomainLifecycle::Created {
            domain.lifecycle = crate::dma_domain::DmaDomainLifecycle::Active;
        }

        // R0.8 §4 / Phase 24.5c: mark only after the mapping committed --
        // a failed map is not delivered-cap use.
        if let Some((device, claim_gen)) = claim_binding {
            let _ = ownership::mark_claim_active(&device, claim_gen);
        }

        Ok(())
    }

    /// F-PC-4 (fix-w25-pmm-cdt): one `dma_ref_count` decrement with a
    /// floor diagnostic. The bare `saturating_sub(1)` clamped an
    /// over-decrement at 0 with no record (under-reported pin beside a
    /// stale mapping -- the fail-open direction). The floor now counts
    /// the masked hits and names the site; the count itself still
    /// cannot go negative.
    fn dma_ref_dec(frame: &mut FrameObject, site: &str) {
        if frame.dma_ref_count == 0 {
            let hits = DMA_REF_FLOOR_HITS.fetch_add(1, Ordering::Relaxed) + 1;
            crate::serial_println!(
                "[CAP] dma_ref_count floor hit at {site} (over-decrement masked; hits {hits})"
            );
            return;
        }
        frame.dma_ref_count -= 1;
    }

    /// R0.6 §2.5: `SYS_DMA_UNMAP`. Remove an exact IOVA → Frame mapping.
    /// The domain cap must have `WRITE`.
    pub(crate) fn dma_domain_unmap(
        &mut self,
        root_cnode: ObjectHandle,
        domain_cptr: u64,
        iova: u64,
        len: u64,
    ) -> Result<(), DmaDomainError> {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(DmaDomainError::CapSpace("CSpace root is dead or recycled"));
        }
        let root_cnode_id = root_cnode.id;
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
        // A-D1-8: on a DID-stamped domain the claim row may carry a
        // hardware twin -- the SLPT entry a dma-programmed window's
        // install planted. The domain holder's own authority releases
        // both halves in one call; an absent twin unmaps no-op, and a
        // build without the program leg absorbs the dry-run refusal.
        // F-DMA-4 (audit-dma-1): the hardware drain runs BEFORE the
        // record retires -- the unmaps used to be discarded with
        // `let _ =`, so a failed hardware unmap left a possibly-live
        // translation beside a dead record and a decremented
        // dma_ref_count. Real drain failures now propagate and keep
        // the record + the retention alive (fail-closed): the next
        // call retries the drain on the intact row, and a torn leaf
        // finds its record still here. The dry-run refusals still
        // absorb -- `UnsupportedMapping`/`DomainNotFound` name the
        // absence of hardware work (no program leg, probe-only or
        // unknown domain), never a failed drain.
        #[cfg(any(test, feature = "iommu"))]
        if let Some(did) = domain.iommu_domain {
            match crate::iommu::unmap_domain_iova(
                crate::iommu::DmaDomainId(did),
                crate::iommu::Iova(iova),
                len,
            ) {
                Ok(_)
                | Err(crate::iommu::IommuError::UnsupportedMapping)
                | Err(crate::iommu::IommuError::DomainNotFound) => {}
                Err(err) => return Err(map_iommu_error(err)),
            }
            // w9-iommu-nested-shadow: the shadowed first-level twin
            // shares the claim row's `(gpa, len)` tuple -- the domain
            // holder's own authority drains both halves in one call.
            match crate::iommu::unmap_domain_fl(
                crate::iommu::DmaDomainId(did),
                crate::iommu::Gpa(iova),
                len,
            ) {
                Ok(_)
                | Err(crate::iommu::IommuError::UnsupportedMapping)
                | Err(crate::iommu::IommuError::DomainNotFound) => {}
                Err(err) => return Err(map_iommu_error(err)),
            }
        }
        // F-PC-4 (fix-w25-pmm-cdt): dec-then-remove -- the count is
        // the frame's pin, so it releases BEFORE the record retires.
        // A frame miss now refuses with the row still intact
        // (retryable); the old order dropped the row first and then
        // reported failure after the committed unmap.
        let frame_ref = domain.mappings[idx].frame_ref;
        let frame = self
            .frame_object_mut(frame_ref)
            .ok_or(DmaDomainError::CapSpace("Frame object missing"))?;
        Self::dma_ref_dec(frame, "dma_domain_unmap");
        let domain = self
            .dma_domain_object_mut(domain_id)
            .ok_or(DmaDomainError::CapSpace("DmaDomain object missing"))?;
        domain.mappings.remove(idx);

        Ok(())
    }

    /// F-39-2-A (39.2 audit, ruling (a)): the frame object covering a
    /// host physical page -- the same bounded registry scan
    /// `cap_owns_phys` runs, but range-covering (a page inside a larger
    /// frame's extent resolves too, and a `size_bits` that would wrap
    /// the extent computation fails closed by not matching). Returns
    /// the registry id `frame_object_mut` accepts.
    #[cfg(any(feature = "iommu-program", test))]
    fn frame_id_covering_phys(&self, phys: u64) -> Option<u64> {
        self.frames
            .iter()
            .position(|slot| {
                slot.object.as_ref().is_some_and(|frame| {
                    frame.size_bits < 64
                        && phys.wrapping_sub(frame.phys_base.as_u64())
                            < (1u64 << frame.size_bits)
                })
            })
            // Registry ids are one-based -- `slot()` resolves `id - 1`.
            .map(|i| i as u64 + 1)
    }

    /// F-39-2-A: retain every frame object covering `phys..phys+len` --
    /// the same `dma_ref_count` mechanism `dma_domain_map` bumps for
    /// `SYS_DMA_MAP`, keyed by resolved phys for the SLPT install path
    /// (`SYS_VIRTIO_DMA_MAP`) whose records name HPAs, not frame caps.
    /// Page-walked; consecutive pages of one object bump once --
    /// retention is per install record, matching the per-map bump.
    /// Fail-closed: a covered page resolving to no live frame object
    /// rolls the partial bump back and refuses -- a partial retention
    /// is a hole the reclaim sweep would hit. The caller holds
    /// CAP_SPACE. Returns the count of distinct frames retained.
    #[cfg(any(feature = "iommu-program", test))]
    pub(crate) fn dma_retain_phys_range(
        &mut self,
        phys: u64,
        len: u64,
    ) -> Result<usize, &'static str> {
        const PAGE: u64 = 0x1000;
        if len == 0 || len % PAGE != 0 || phys % PAGE != 0 {
            return Err("dma range not page-aligned");
        }
        let end = phys.checked_add(len).ok_or("dma range wraps")?;
        let mut retained = 0usize;
        let mut last_id = u64::MAX;
        let mut cursor = phys;
        while cursor < end {
            let Some(id) = self.frame_id_covering_phys(cursor) else {
                self.dma_release_phys_range(phys, cursor - phys);
                return Err("dma range covers no live frame");
            };
            if id != last_id {
                if self.frame_object_mut(id).is_none() {
                    self.dma_release_phys_range(phys, cursor - phys);
                    return Err("dma range covers no live frame");
                }
                let frame = self.frame_object_mut(id).unwrap();
                // F-CS-3: saturate parity with dma_domain_map -- the
                // defended property is only never-wrap-in-one-step.
                // Saturation under-counts past MAX (dropped
                // increments), so a saturated count unwinds toward 0
                // early -- fail-open, not retained.
                frame.dma_ref_count = frame.dma_ref_count.saturating_add(1);
                last_id = id;
                retained += 1;
            }
            cursor += PAGE;
        }
        Ok(retained)
    }

    /// F-39-2-A: the symmetric release -- walk `phys..phys+len` and
    /// decrement `dma_ref_count` once per distinct covering object,
    /// the same dedup the retain applies (retention makes the walk
    /// stable: a retained frame cannot be reclaimed mid-record, so
    /// phys → object resolves identically at bump and release). A page
    /// resolving to nothing is skipped, never panic -- release also
    /// runs on the install-failure unwind where a mid-range hole is
    /// what failed the retain. Returns the count of distinct frames
    /// released.
    #[cfg(any(feature = "iommu-program", test))]
    pub(crate) fn dma_release_phys_range(&mut self, phys: u64, len: u64) -> usize {
        const PAGE: u64 = 0x1000;
        let Some(end) = phys.checked_add(len) else {
            return 0;
        };
        let mut released = 0usize;
        let mut last_id = u64::MAX;
        let mut cursor = phys;
        while cursor < end {
            if let Some(id) = self.frame_id_covering_phys(cursor) {
                if id != last_id {
                    if let Some(frame) = self.frame_object_mut(id) {
                        Self::dma_ref_dec(frame, "dma_release_phys_range");
                    } else {
                        // F-PC-4: a resolved id that names no live
                        // frame must not pass unlogged.
                        crate::serial_println!(
                            "[CAP] dma_release_phys_range: frame {} missing -- ref dec skipped",
                            id
                        );
                    }
                    last_id = id;
                    released += 1;
                }
            }
            cursor += PAGE;
        }
        released
    }

    /// R0.6 §3.2: `SYS_DMA_DOMAIN_QUIESCE`.  Kernel-enforced quiescence of
    /// a `DmaDomain`.  The domain cap must have `WRITE`.
    ///
    /// Without the milestone arm, the only success path is a
    /// domain with no attached devices: there is no device context to
    /// re-point and no cached IOTLB state.  Any attached device makes the
    /// quiesce fail-closed to `Quarantined` (no containment). P35.2:
    /// under the milestone arm the attached case runs the hardware leg
    /// (`quiesce_attached_hardware_leg`) -- `Quiesced` +
    /// `containment_confirmed` iff the primitive proved (P35-R2).
    pub(crate) fn dma_domain_quiesce(
        &mut self,
        root_cnode: ObjectHandle,
        domain_cptr: u64,
    ) -> Result<(), DmaDomainError> {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(DmaDomainError::CapSpace("CSpace root is dead or recycled"));
        }
        let root_cnode_id = root_cnode.id;
        let domain_cap =
            self.lookup_dma_domain_cap(root_cnode_id, domain_cptr, CapRights::WRITE)?;
        self.kernel_quiesce_dma_domain(domain_cap.object_ref)
    }

    /// R-19-3 §3.5: kernel-initiated quiesce on a drained domain -- the same
    /// §3.2 sequence the cap path runs, minus the cap lookup (the drain's
    /// entries have no surviving cap by construction). In the software
    /// model the sequence resolves on the lifecycle side: no
    /// `iommu-program` backend ⇒ an attached device is unprovable and the
    /// transition fails closed to `Quarantined` with
    /// `containment_confirmed = false`.
    /// REV-08: the transition itself lives in
    /// `kernel_quiesce_dma_domain_unlocked`; this wrapper runs it on the
    /// live object under the caller's CAP_SPACE hold (the cap-gated user
    /// path -- `dma_domain_quiesce` -- holds it legitimately).
    /// NEW-2 (§19.C2): is `phys` owned by the capability system? A live
    /// `FrameObject` at that base, or a page inside a live untyped's
    /// range. Bounded scan over the frame and untyped registries only --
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
                // F-CAP2-2: wrap-safe range predicate -- an untyped
                // whose `[base, base + size)` crosses u64::MAX still
                // reports its pages owned (the same shape
                // `frame_id_covering_phys` carries); `size()` already
                // saturates to 0 for `size_bits >= 64`, matching that
                // arm's `size_bits < 64` guard.
                if p.wrapping_sub(base) < untyped.size() {
                    return true;
                }
            }
        }
        false
    }

    /// NEW-1: release the park-gate `dying` latches on every vCPU of a
    /// Vm -- used when a Vm candidate survives (referenced or pinned) so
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
                vcpu.dying_mirror.store(false, core::sync::atomic::Ordering::Release);
            }
        }
    }

    fn kernel_quiesce_dma_domain(&mut self, domain_id: u64) -> Result<(), DmaDomainError> {
        let (lifecycle, has_devices, containment_confirmed) = {
            let domain = self
                .dma_domain_object_mut(domain_id)
                .ok_or(DmaDomainError::CapSpace("DmaDomain object missing"))?;
            (
                domain.lifecycle,
                !domain.attached_devices.is_empty(),
                domain.containment_confirmed,
            )
        };
        let mut claim = DmaDomainClaim {
            pre_lifecycle: lifecycle,
            has_attached_devices: has_devices,
            already_eligible: false,
            post_lifecycle: lifecycle,
            // The flag is monotonic: the claim seeds the live value
            // (the drain-side idiom), so a refusal's commit is
            // byte-identical -- only the body's transition arms
            // rewrite it.
            post_containment_confirmed: containment_confirmed,
            hardware_quiesce: None,
        };
        // P35.2 (i) / DQ-35-2(a): under the milestone arm the attached
        // case runs the hardware quiesce leg right here -- the door holds
        // CAP_SPACE and the leg takes SMOKE_MANAGER in the established
        // order. `Quiesced`+confirmed lands only on proof; failure
        // writes the byte-identical `Quarantined`+unconfirmed terminal.
        // Every other shape -- no attached devices, a non-quiesceable
        // lifecycle, or any non-milestone build -- keeps the software
        // transition verbatim.
        #[cfg(all(
            not(test),
            feature = "iommu-program",
            feature = "virtio",
            feature = "r02b-i1-logical-topology"
        ))]
        let result = if claim.has_attached_devices
            && matches!(
                claim.pre_lifecycle,
                crate::dma_domain::DmaDomainLifecycle::Created
                    | crate::dma_domain::DmaDomainLifecycle::Active
            )
        {
            let iommu_did = self
                .dma_domain_object(domain_id)
                .and_then(|domain| domain.iommu_domain);
            quiesce_attached_hardware_leg(
                &mut claim,
                iommu_did,
                crate::dma_domain::DmaDomainLifecycle::Quiesced,
                self,
            )
        } else {
            kernel_quiesce_dma_domain_unlocked(&mut claim)
        };
        #[cfg(not(all(
            not(test),
            feature = "iommu-program",
            feature = "virtio",
            feature = "r02b-i1-logical-topology"
        )))]
        let result = kernel_quiesce_dma_domain_unlocked(&mut claim);
        if let Some(domain) = self.dma_domain_object_mut(domain_id) {
            // m-35-3: the closing drain may have delivered a CE-clear-
            // window fault that already walked the domain off its
            // pre-state -- the fault's verdict is newer than the claim's
            // post state (the complete_drain_entry live_pre discipline,
            // door-side). Only commit when the domain still reads pre.
            if domain.lifecycle == claim.pre_lifecycle {
                domain.lifecycle = claim.post_lifecycle;
                domain.containment_confirmed = claim.post_containment_confirmed;
            }
        }
        result
    }

    /// REV-08 / ruling 12 -- drain step 1 (CLAIM) on a held space:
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
            // Quarantined-unconfirmed / Faulted / Quiescing -- not
            // quiesceable; keep the deferred work (re-enqueue).
            return ClaimOutcome::Retain;
        }
        if CLAIMED_RECLAIM.lock().push(handle).is_err() {
            return ClaimOutcome::Retain; // bounded == table; unreachable
        }
        let mut claim = DmaDomainClaim {
            pre_lifecycle: domain.lifecycle,
            has_attached_devices: !domain.attached_devices.is_empty(),
            already_eligible: eligible,
            post_lifecycle: domain.lifecycle,
            post_containment_confirmed: domain.containment_confirmed,
            hardware_quiesce: None,
        };
        // P35.2 (ii) / DQ-35-2(a): the deferred-drain arm -- under the
        // milestone triple an attached domain's quiesce runs the hardware
        // leg at this ratified door boundary, inside the claim's own
        // CAP_SPACE hold (CAP_SPACE → SMOKE_MANAGER -- the `drain_faults`
        // precedent). Proof commits `Quarantined`+confirmed -- the shared
        // CE-clear sequence IS the quarantine posture -- so
        // `complete_drain_entry` frees the revoked domain (the
        // permanent-wedge arm closes); a refusal writes the
        // byte-identical unconfirmed terminal and the entry retains.
        // The lifecycle gate above bounds a claimed non-eligible entry
        // to Created|Active.
        #[cfg(all(
            not(test),
            feature = "iommu-program",
            feature = "virtio",
            feature = "r02b-i1-logical-topology"
        ))]
        if !claim.already_eligible && claim.has_attached_devices {
            claim.hardware_quiesce = Some(quiesce_attached_hardware_leg(
                &mut claim,
                domain.iommu_domain,
                crate::dma_domain::DmaDomainLifecycle::Quarantined,
                self,
            ));
        }
        ClaimOutcome::Claimed(claim)
    }

    /// REV-08 / ruling 12 -- drain step 3 (REACQUIRE + REVALIDATE + FREE)
    /// on a held space: release the claim, re-verify the generation and
    /// zero references under this hold, commit the quiesce snapshot iff
    /// the live lifecycle is still the claimed one (a divergent
    /// transition -- e.g. a fault quarantine -- wins and the entry retries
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
            return false; // freed or recycled meanwhile -- nothing owed
        }
        if self.object_referenced(CapType::DmaDomain, handle) {
            // Re-authorized while claimed -- not orphan work, drop.
            return false;
        }
        if !claim.already_eligible {
            let live_pre = self
                .dma_domain_object(handle.id)
                .map_or(false, |d| d.lifecycle == claim.pre_lifecycle);
            if !live_pre {
                // Another transition landed while we quiesced -- re-run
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
            // Still retained -- the claimed entry returns to the queue;
            // the flag marks live deferred work for the next drain.
            let _ = enqueue_pending_reclaim(handle, PinReason::DomainNotEligible);
            mark_orphan_work();
            return false;
        }
        let mut report = DestroyCspaceReport::empty();
        self.free_dma_domain(handle, &mut report)
    }

    /// G-19-1 / R-20-1: the caller-side claim pass -- a door under
    /// `CAP_SPACE` batch-pops `PENDING_RECLAIM` (bounded == the queue,
    /// never re-enqueued entries of this pass), claims each handle
    /// through `claim_drain_entry`, and returns the `Claimed` snapshots
    /// for the caller to hand to the reclaim thread OUTSIDE the hold.
    /// `Retain` re-enqueues inside the hold verbatim (E9's order);
    /// `Drop`/`Claimed` are dropped/forwarded -- no body runs here.
    pub(crate) fn claim_reclaim_batch(
        &mut self,
    ) -> heapless::Vec<(ObjectHandle, DmaDomainClaim), MAX_DMA_DOMAINS> {
        let mut batch: heapless::Vec<(ObjectHandle, PinReason), MAX_DMA_DOMAINS> =
            heapless::Vec::new();
        while let Some(entry) = PENDING_RECLAIM.lock().pop() {
            if batch.push(entry).is_err() {
                break;
            }
        }
        let mut claimed: heapless::Vec<(ObjectHandle, DmaDomainClaim), MAX_DMA_DOMAINS> =
            heapless::Vec::new();
        for (handle, reason) in batch {
            match self.claim_drain_entry(handle) {
                ClaimOutcome::Claimed(claim) => {
                    if claimed.push((handle, claim)).is_err() {
                        // Capacity == the claimed set: a claim can
                        // never outnumber slots, so the push cannot
                        // fail -- but if the bound is broken the
                        // claimed-set entry must not strand: release
                        // it so the orphan sweep re-drives the slot.
                        unclaim_reclaim(handle);
                    }
                }
                ClaimOutcome::Retain => {
                    let _ = enqueue_pending_reclaim(handle, reason);
                }
                ClaimOutcome::Drop => {}
            }
        }
        claimed
    }

    /// R-19-3 §3.5 drain body over an already-held space -- the host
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
        // REV-03: same generic orphan progress as the kernel wrapper --
        // bounded sweeps until a full clean revolution or the visit cap.
        let mut visits = 0usize;
        let mut clean = 0usize;
        let mut rev_epoch = ORPHAN_STATE.load(Ordering::Acquire);
        while visits < REGISTRY_SLOTS_TOTAL && (ORPHAN_STATE.load(Ordering::Acquire) & 1) != 0 {
            let sweep = self.orphan_sweep(ORPHAN_SWEEP_BUDGET);
            visits += sweep.visited;
            freed += sweep.freed;
            if sweep.retained == 0 {
                clean += sweep.visited;
                if clean >= REGISTRY_SLOTS_TOTAL {
                    // NEW-3 test seam: a concurrent set lands after the
                    // revolution's last sweep -- the CAS must fail and the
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

    /// REV-08 test seams: the claimed in-flight set -- inspect its depth
    /// and fabricate a claimed entry (a second drainer's in-flight work).
    #[cfg(test)]
    pub(crate) fn claimed_reclaim_len() -> usize {
        CLAIMED_RECLAIM.lock().len()
    }

    #[cfg(test)]
    pub(crate) fn test_force_claimed(handle: ObjectHandle) {
        let _ = CLAIMED_RECLAIM.lock().push(handle);
    }

    /// R-19-3 test seam: the queue is kernel-global -- tests flush it
    /// directly in setup so no sibling test's leftovers leak across.
    #[cfg(test)]
    pub(crate) fn test_clear_pending_reclaim() {
        PENDING_RECLAIM.lock().clear();
        CLAIMED_RECLAIM.lock().clear();
    }

    /// R-21-2 test seam: order-monitor keys for the private reclaim
    /// statics so host tests can register them by address.
    #[cfg(test)]
    pub(crate) fn test_reclaim_monitor_keys() -> (usize, usize) {
        (
            PENDING_RECLAIM.monitor_key(),
            CLAIMED_RECLAIM.monitor_key(),
        )
    }

    /// G-19-1 test seam: order-monitor key for the thread's work queue --
    /// registered at leaf rank so a pin can assert it is never acquired
    /// under any hold (zero edges into it).
    #[cfg(test)]
    pub(crate) fn test_reclaim_work_monitor_key() -> usize {
        RECLAIM_WORK.monitor_key()
    }

    /// R-21-2 test seam: raw `ORPHAN_STATE` (bit0 pending, rest epoch)
    /// for the CAS interleave test.
    #[cfg(test)]
    pub(crate) fn test_orphan_state_raw() -> u64 {
        ORPHAN_STATE.load(Ordering::Acquire)
    }

    /// Phase 25.9 (P25-R8 / DQ-25-7): resolve a hardware-programmed VT-d
    /// domain id -- the `iommu_domain` binding the attach path
    /// materializes -- to the live `DmaDomainObject` registry id.  A DID
    /// no live domain claims resolves to `None`; the fault drain keeps
    /// those as kernel-level records, never panics.
    pub(crate) fn dma_domain_by_iommu_did(&self, did: u16) -> Option<u64> {
        self.dma_domains
            .iter()
            .enumerate()
            .find_map(|(index, slot)| match slot.object.as_ref() {
                Some(object) if object.iommu_domain == Some(did) => Some(index as u64 + 1),
                _ => None,
            })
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
        // The only `iommu-program` caller (`drain_unit_faults`) already
        // holds `SMOKE_MANAGER` -- the quarantine leg borrows it rather
        // than re-locking (CAP_SPACE → SMOKE_MANAGER order preserved).
        #[cfg(feature = "iommu-program")] manager: &crate::iommu::IommuManager,
    ) {
        // Record the first fault and increment the count, then release the
        // borrow so the quarantine attempt can re-borrow `self`.
        let (notif_id, lifecycle, fault_count, budget) = {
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
                    let success = self.dma_domain_attempt_quarantine(
                        domain_id,
                        #[cfg(feature = "iommu-program")]
                        manager,
                    );
                    (crate::dma_domain::DmaDomainLifecycle::Quarantined, success)
                } else {
                    (crate::dma_domain::DmaDomainLifecycle::Faulted, false)
                }
            }
            crate::dma_domain::DmaDomainLifecycle::Quarantined => {
                // Already terminal; nothing changes.
                (crate::dma_domain::DmaDomainLifecycle::Quarantined, false)
            }
        };

        {
            let Some(domain) = self.dma_domain_object_mut(domain_id) else {
                return;
            };
            domain.lifecycle = next_lifecycle;
            if next_lifecycle == crate::dma_domain::DmaDomainLifecycle::Quarantined {
                // The flag is monotonic: a re-fault on the terminal
                // `Quarantined` arm yields `false`, and a committed
                // containment must never clear.
                domain.containment_confirmed |= containment_confirmed;
            }
            // P37-R2/R5: the delivered record's lifecycle outcome is part
            // of the verbatim chain -- the transition plus the committed
            // containment flag state.
            crate::serial_println!(
                "[P37-FAULT] domain={} lifecycle {:?} -> {:?} fault_count={} containment_confirmed={}",
                domain_id,
                lifecycle,
                next_lifecycle,
                fault_count,
                domain.containment_confirmed
            );

            // §4.6 owner notification: word0 (reason) + label (domain hint),
            // no capability slots.
            if let Some(notif_id) = notif_id {
                if self.notification_mut(notif_id).is_some() {
                    // Pack fault reason into low 32 bits and the domain id as a
                    // source hint into the high 32 bits.
                    let word = (reason & 0xffff_ffff) | ((domain_id & 0xffff_ffff) << 32);
                    // F-20-7 + IPC-FASE4-corr (F-IPC4-REV-2): the fault
                    // signal runs the same bound-consult legs the door
                    // uses -- a bound TCB parked on an endpoint is
                    // spliced and armed, not just the wait queue.
                    match self.signal_notification_word_deliver_id(notif_id, word) {
                        Some(SignalDelivery::BoundWaiter {
                            thread_idx,
                            generation,
                            word,
                        }) => {
                            // w25-ipc-signal-wake (F-IE-1): stamp + wake
                            // revalidate the (idx, generation) the bound
                            // consult resolved under this same hold --
                            // `alloc_slot` is not CAP-serialized, so a
                            // remote delete+spawn in the gap must not
                            // inherit either.
                            let armed = crate::sched::scheduler::with_tcb_mut_if_generation(
                                thread_idx,
                                generation,
                                |tcb| {
                                    tcb.notification_bits = word;
                                    tcb.ipc_notified = true;
                                    tcb.ipc_deadline = 0;
                                    tcb.ipc_timed_out = false;
                                },
                            );
                            if armed.is_some() {
                                crate::sched::scheduler::unblock_thread_if_generation(
                                    thread_idx, generation,
                                );
                            }
                        }
                        Some(SignalDelivery::QueueWaiter {
                            thread_idx,
                            generation,
                            word,
                        }) => {
                            // w25-ipc-signal-wake (F-IE-1): same
                            // generation-exact stamp+wake as the door
                            // arm -- a recycled slot drops both.
                            let armed = crate::sched::scheduler::with_tcb_mut_if_generation(
                                thread_idx,
                                generation,
                                |tcb| {
                                    tcb.notification_bits = word;
                                },
                            );
                            if armed.is_some() {
                                crate::sched::scheduler::unblock_thread_if_generation(
                                    thread_idx, generation,
                                );
                            }
                        }
                        Some(SignalDelivery::Idle) | None => {}
                    }
                }
            }
        }
    }

    /// R0.6 §4.5: attempt to re-point every attached device to the blocked
    /// context and flush the domain-scoped IOTLB.  Returns `true` only when
    /// the complete sequence can be proven.  In the default (TCG-only) build
    /// no `iommu-program` backend is compiled, so the attempt fails closed.
    ///
    /// R0.7 25.13b (F-4): under `iommu-program` the leg is real -- the
    /// manager quiesces+clears the context entries of EVERY device still
    /// assigned to the domain's stamped DID (siblings included: same
    /// domain, same DID, same blast radius) and runs the domain-scoped
    /// `InvalidatePlan`; `containment_confirmed` is set only when the
    /// whole sequence proves out. A domain that never materialized a DID
    /// could never have been programmed -- contained by construction
    /// unless its `attached_devices` records claim otherwise (an
    /// inconsistent pair fails closed).
    fn dma_domain_attempt_quarantine(
        &mut self,
        domain_id: u64,
        #[cfg(feature = "iommu-program")] manager: &crate::iommu::IommuManager,
    ) -> bool {
        let Some(domain) = self.dma_domain_object(domain_id) else {
            return false;
        };

        // Hardware steps are behind the `iommu-program` feature chain.
        // Without a programmed backend the transition is not provable.
        #[cfg(feature = "iommu-program")]
        {
            let confirmed = match domain.iommu_domain {
                Some(did) => manager
                    .quarantine_domain(crate::iommu::DmaDomainId(did))
                    .is_ok(),
                None => domain.attached_devices.is_empty(),
            };
            // P37-R2/R4: the containment verdict journals where the
            // proof commits -- the CE re-point + domain-scoped flush
            // outcome, verbatim.
            crate::serial_println!(
                "[P37-FAULT] quarantine domain={} did={:?} containment_confirmed={}",
                domain_id,
                domain.iommu_domain,
                confirmed
            );
            confirmed
        }

        #[cfg(not(feature = "iommu-program"))]
        {
            // No programmed backend exists to prove the hardware half --
            // the verdict fails closed and the journal says so.
            crate::serial_println!(
                "[P37-FAULT] quarantine domain={} did={:?} containment_confirmed=false",
                domain_id,
                domain.iommu_domain
            );
            false
        }
    }

    /// R0.6 §4.3/§4.6: `SYS_DMA_DOMAIN_GETFAULT` -- read-only poll of the
    /// first recorded fault record.  Requires `READ` on the domain cap.
    pub(crate) fn dma_domain_get_fault(
        &self,
        root_cnode: ObjectHandle,
        domain_cptr: u64,
    ) -> Result<Option<crate::dma_domain::DmaFault>, DmaDomainError> {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(DmaDomainError::CapSpace("CSpace root is dead or recycled"));
        }
        let root_cnode_id = root_cnode.id;
        let domain_cap = self.lookup_dma_domain_cap(root_cnode_id, domain_cptr, CapRights::READ)?;
        let domain_id = domain_cap.object_ref;
        let domain = self
            .dma_domain_object(domain_id)
            .ok_or(DmaDomainError::CapSpace("DmaDomain object missing"))?;
        Ok(domain.fault_log.first().copied())
    }

    /// R0.6 §6: `SYS_DMA_ATTACH_DEVICE(domain_cptr, device_cptr)`.
    ///
    /// Requires `WRITE` on the `DmaDomain` cap and a `VirtioDevice` pure
    /// device handle (R0_E1 row 64 -- the retired `VM_AUTHORITY_TAG`
    /// overload no longer exists) as the §6.4 authority presentation.
    /// The kernel gathers the `IommuAssignmentInput` internally (A-17-a),
    /// consults the `DeviceBroker` policy (A-17-b), and then enforces the
    /// §5.1 IR precondition.  R0.7 step 25.8 re-pointed that gate from the
    /// blanket `UnsupportedBackend` refusal to the covering unit's
    /// published IR state: attach proceeds only when IR is enabled AND
    /// the device's source-id IRTE is programmed; absent/unsupported
    /// stays fail-closed.  R0.7 25.10 lands the
    /// `iommu-program`+`virtio`+`r02b-i1-logical-topology` production arm
    /// (the broker and frozen inventory exist only under the topology
    /// feature): coverage → broker policy → IR check →
    /// `program_device_context` → bookkeeping, with the DID stamped onto
    /// `DmaDomainObject.iommu_domain` once the hardware leg succeeds.
    /// The §6.5 predicate evidence has no production source yet, so the
    /// policy verdict stays fail-closed `Blocked` in this phase -- the
    /// ordering and post-gate chain are complete behind it.
    pub(crate) fn dma_domain_attach_device(
        &mut self,
        root_cnode: ObjectHandle,
        domain_cptr: u64,
        device_cptr: u64,
    ) -> Result<(), DmaDomainError> {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(DmaDomainError::CapSpace("CSpace root is dead or recycled"));
        }
        let root_cnode_id = root_cnode.id;

        #[cfg(all(
            not(test),
            feature = "iommu-program",
            feature = "virtio",
            feature = "r02b-i1-logical-topology"
        ))]
        {
            let domain_cap =
                self.lookup_dma_domain_cap(root_cnode_id, domain_cptr, CapRights::WRITE)?;
            let domain_id = domain_cap.object_ref;

            // The map door's lifecycle gate, mirrored: attach proceeds
            // only on `Created`/`Active`. `Quiesced` and `Quarantined`
            // are teardown-side terminals -- a quarantined domain is
            // never re-armed by a bare attach; re-activation is the
            // reclaim path's verdict, not this door's.
            let domain = self
                .dma_domain_object(domain_id)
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

            let device_cap = self
                .lookup_slot_cap(root_cnode_id, device_cptr)
                .ok_or(DmaDomainError::CapSpace("no device cap at cptr"))?;
            if device_cap.cap_type != CapType::VirtioDevice {
                return Err(DmaDomainError::InvalidArgument(
                    "device cap is not a VirtioDevice",
                ));
            }
            // F-VIO-1 residue: a handle whose slot was freed and reused names a
            // different device -- refuse it (see `virtio_handle_names_live_entry`).
            if !virtio_handle_names_live_entry(&device_cap) {
                return Err(DmaDomainError::InvalidState(
                    "VirtioDevice handle is stale (slot reused)",
                ));
            }
            if !device_cap.has_right(CapRights::READ) {
                return Err(DmaDomainError::NoAuthority);
            }

            let (bdf, pci_bdf, device_id) = {
                let Some(inner) = crate::virtio::handoff::with_entry(
                    device_cap.object_ref,
                    |entry| {
                        if !entry.active {
                            return None;
                        }
                        let bdf = entry.bdf;
                        let pci_bdf =
                            PciBdf::new(bdf.segment, bdf.bus, bdf.device, bdf.function).ok()?;
                        Some((bdf, pci_bdf, DeviceId::Pci(pci_bdf)))
                    },
                ) else {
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
            // R0.7 25.10: coverage/unit/RMRR/IR evidence is real -- read from
            // the frozen inventory. 33.1 (P33-R2 / DQ-33-1(a)): the §6.5
            // predicate fields (downstream-port P2P translation, ACS
            // forwarding state, unsafe-capability set, peer-group key) are
            // now real too -- read from the endpoint record's authored
            // cap-chain evidence (`pci::capchain`'s ECAM walk, authored at
            // join). A record the walk never reached -- unprobed or absent
            // -- keeps the honest-unknown fail-closed shape `evaluate`
            // blocks exactly as the pre-33.1 literals did; nothing
            // silently widens the gate.
            let input = {
                let tree = PHASE2_STATE.get().map(|s| &s.device_tree);
                let (coverage, iommu_unit, rmrr_covered) = match tree {
                    Some(tree) => {
                        let coverage = resolve_protection(tree, &device_id);
                        let iommu_unit = tree.resolve_device_iommu(&device_id);
                        // R0.7 25.7 (P25-R7): firmware RMRR deny entries are
                        // part of the same inventory snapshot the coverage
                        // verdict reads.
                        let rmrr_covered = tree.rmrr_covers(&device_id);
                        (coverage, iommu_unit, rmrr_covered)
                    }
                    None => (DeviceProtection::Blocked, None, false),
                };
                // The §6.5 fields follow the record's authored evidence
                // verbatim; `FAIL_CLOSED` is the unprobed/absent shape.
                let sec65 = tree.map_or(
                    crate::platform::device_tree::Sec65Assignment::FAIL_CLOSED,
                    |tree| tree.sec65_assignment(&device_id),
                );
                // R0.7 25.13b (F-5): the §5.1 gate no longer consults this
                // frozen snapshot -- its `IommuIrState` can never name a sid
                // that is only recorded by `program_device_irte` during
                // attach (circularity). The gate leg below runs
                // program→record→verdict on the covering unit's LIVE `ir`
                // state via `iommu::attach_gate_program_irte`.
                IommuAssignmentInput {
                    device_id,
                    bdf: Some(pci_bdf),
                    coverage,
                    iommu_unit,
                    downstream_port_translates_p2p: sec65.downstream_port_translates_p2p,
                    acs: IommuAcsEvidence {
                        peer_forwarding_disabled: sec65.acs_peer_forwarding_disabled,
                    },
                    peer_group: sec65.peer_group,
                    peer_group_members_assigned: false,
                    unsafe_capabilities: IommuUnsafeCapabilities {
                        sriov_enabled: sec65.unsafe_caps.sriov_enabled,
                        ari_enabled: sec65.unsafe_caps.ari_enabled,
                        ats_enabled: sec65.unsafe_caps.ats_enabled,
                        pri_enabled: sec65.unsafe_caps.pri_enabled,
                        pasid_enabled: sec65.unsafe_caps.pasid_enabled,
                    },
                    rmrr_covered,
                    // DQ-25-6: no backend programs identity mappings in this
                    // phase, so no caller requests the P25-R7 escape hatch.
                    identity_map_policy: false,
                }
            };

            // A-17-b: broker policy verdict -- coverage, custody, lifecycle,
            // and the §6.5 predicates, in that order.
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

            // §5.1 IR gate on LIVE runtime state (R0.7 25.13b, F-5):
            // `attach_gate_program_irte` programs the device's IRTE on the
            // covering unit, records the sid on the unit's live `ir`, and
            // runs `attach_verdict` on that record -- coverage → policy →
            // IRTE program → record → verdict, before any issuance or
            // context programming. A refused verdict unwinds inside the
            // leg; post-gate failures unwind the sid record via
            // `unprogram_irte_for_attach` (or the detach leg once an
            // assignment exists), provenance-gated by the returned
            // `GateIrteLease` (M-34-1): a slot that pre-dated the gate is
            // preserved, not torn down. Gate refusals keep their historical
            // fail-closed `UnsupportedBackend` face.
            let irte_lease = match crate::iommu::attach_gate_program_irte(bdf) {
                Ok(lease) => lease,
                Err(err) => {
                    return Err(match err {
                        crate::iommu::IommuError::UnsafeToEnable
                        | crate::iommu::IommuError::UnsupportedIommu => {
                            DmaDomainError::UnsupportedBackend(
                                "interrupt remapping is a precondition for device assignment and the covering unit refused the device's IRTE",
                            )
                        }
                        other => map_iommu_error(other),
                    });
                }
            };

            // ── §6.4.1 presentation → hardware → bookkeeping (25.10) ────
            //
            // The broker issues the attachment token against the domain's
            // live broker token; the iommu-side domain is created (first
            // attach) bound to the authority that token builds, or reused
            // via the stamped DID (re-attach -- one domain ↔ one DID,
            // P25-R4). `attach_and_program_device` runs the hardware leg;
            // only after it succeeds does the object record the DID stamp
            // and the attachment token. Every failure unwinds the issuance
            // (`clear_dma_attachment`) so a retry is not wedged.
            let (domain_token, memory_domain, bound_did) = {
                let domain = self
                    .dma_domain_object(domain_id)
                    .ok_or(DmaDomainError::CapSpace("DmaDomain object missing"))?;
                (
                    domain.broker_token(),
                    domain.memory_domain,
                    domain.iommu_domain,
                )
            };
            let attachment_token = {
                let domain = self
                    .dma_domain_object(domain_id)
                    .ok_or(DmaDomainError::CapSpace("DmaDomain object missing"))?;
                let mut broker_guard = PHASE2_BROKER.lock();
                let Some(broker) = broker_guard.as_mut() else {
                    return Err(DmaDomainError::InvalidState(
                        "device broker not initialized",
                    ));
                };
                broker
                    .issue_dma_attachment(device_id, domain, domain_token)
                    .map_err(|err| {
                        // 33.4b: name the refusing BrokerError class and
                        // the device's broker-lifecycle state at the
                        // refusal site -- the claim→broker gap evidence.
                        crate::serial_println!(
                            "[P33-ATTACH] refused dev={:?} err={:?} lifecycle={:?}",
                            device_id,
                            err,
                            broker.lifecycle_of(device_id),
                        );
                        DmaDomainError::InvalidState(
                            "device attachment issuance refused by broker",
                        )
                    })?
            };

            fn unwind_issuance(
                device_id: DeviceId,
                domain_token: crate::platform::broker::authority::DmaDomainToken,
            ) {
                if let Some(broker) = PHASE2_BROKER.lock().as_mut() {
                    // n-34-4: the `let _ =` is safe ONLY because token
                    // equality is unfailable on this path -- the same
                    // `domain_token` object was presented to
                    // `issue_dma_attachment`, so the recorded
                    // `attachment_domain` always names it. A path that
                    // re-binds or re-mints between issue and unwind would
                    // turn this silent ignore into a permanent
                    // `attachment_issued` wedge.
                    let _ = broker.clear_dma_attachment(device_id, domain_token);
                }
            }

            let iommu_did = match bound_did {
                Some(did) => crate::iommu::DmaDomainId(did),
                None => {
                    let opened = crate::platform::broker::authority::DmaDomainAuthority::<
                        { crate::iommu::MAX_AUTHORITY_RANGES },
                    >::new(memory_domain, domain_token, attachment_token)
                    .map_err(|_| {
                        DmaDomainError::InvalidState(
                            "attachment token does not bind to this domain",
                        )
                    })
                    .and_then(|authority| {
                        crate::iommu::open_authorized_domain(authority)
                            .map_err(map_iommu_error)
                    });
                    match opened {
                        Ok(did) => did,
                        Err(err) => {
                            // F-5: a gate-created IRTE must not survive a
                            // post-gate refusal -- no detach leg can reach
                            // it yet (no assignment was ever recorded).
                            // The lease preserves a pre-gate slot (M-34-1).
                            crate::iommu::unprogram_irte_for_attach(irte_lease);
                            unwind_issuance(device_id, domain_token);
                            return Err(err);
                        }
                    }
                }
            };
            // ── P34-R2 / DQ-34-1(a), generalized per DQ-35-3(a) (35.2):
            // the claim-authorized retirement of a boot-held binding
            // runs at exactly this point -- after the claim authorization
            // is transitively proven (`issue_dma_attachment` succeeded
            // under the 33.4b same-owner live-generation predicate) and
            // the target DID is resolved or bound (`bound_did` reuse or
            // `open_authorized_domain`), immediately before
            // `attach_and_program_device` re-arms what the retirement
            // drops. ─────────────────────────────────────────────────
            //
            // The door's leg of the predicate is the capless survey:
            // the live assignment's DID names a boot-held domain only
            // when NO CSpace `DmaDomainObject` stamps it --
            // `dma_domain_by_iommu_did` resolving `None` is the
            // CSpace-absence proof. The {blocked} member of the
            // exclusion set lives inside the manager lattice (the
            // blocked DID is never stamped, so it reaches the call and
            // no-ops `Ok` -- already-detached needs no retirement). A
            // stamped DID (a claim-bound `DmaDomainObject` already owns
            // the live binding) skips the drain entirely; the attach
            // then fails closed at `assign_device`'s re-point legality,
            // byte-identical to every pre-release refusal.
            //
            // 35.2 (iii): `drain_held_binding` is the release arm
            // generalized -- the gate prefix is verbatim release's, an
            // idle binding delegates to `release_held_binding`, and a
            // LIVE held binding (an armed queue or recorded mappings)
            // runs the disarm→revoke→fault-probe→detach handshake. The
            // caller's own CAP_SPACE hold (`self`) is threaded through
            // so the probe's closing `drain_faults` pass delivers under
            // the CAP_SPACE → SMOKE_MANAGER order.
            //
            // On the handshake's typed refusal the post-gate unwind runs
            // exactly as a release refusal today --
            // `unprogram_irte_for_attach` drops a gate-created IRTE
            // through the lease (a slot that pre-dated the gate is
            // preserved, byte-identical; the live assignment never
            // moved), `unwind_issuance` clears the attachment token,
            // `Err` returns -- the boot binding stays byte-identical
            // INCLUDING its MSI route (M-34-1 -- the drain arm sits
            // post-gate, so its refusals preserve pre-gate IRTEs). A
            // retired-then-failed attach leaves the device parked in the
            // blocked domain (DQ-34-4(a): no best-effort restore of a
            // binding the claim just retired) and un-stamps the handoff
            // entry's stale DID (m-34-1: parked = denied to
            // `SYS_VIRTIO_DMA_MAP`). The retirement's IRTE drop is
            // re-armed inside `attach_and_program_device` itself (the
            // IR-on leg programs before `attach_device`), and
            // `set_iommu_domain_for_bdf` re-stamps the handoff entry on
            // success (P34-R3).
            let mut released_held = false;
            if let Some(live_did) = crate::iommu::assignment_domain(bdf) {
                if self.dma_domain_by_iommu_did(live_did.0).is_none() {
                    if let Err(err) = crate::iommu::drain_held_binding(bdf, live_did, self) {
                        crate::iommu::unprogram_irte_for_attach(irte_lease);
                        unwind_issuance(device_id, domain_token);
                        return Err(map_iommu_error(err));
                    }
                    released_held = true;
                }
            }

            if let Err(err) = crate::iommu::attach_and_program_device(iommu_did, bdf) {
                // Detach re-keys any assignment `attach_device` recorded
                // (and drops the IRTE through `unprogram_device_context`);
                // `unprogram_irte_for_attach` is the backstop for partial
                // states where no assignment exists for detach to match --
                // the lease keeps it provenance-gated (M-34-1).
                // F-SD-6 (corr-w25-space-doors): the detach result was
                // discarded -- a failed revert leaves the context
                // programmed behind a refused attach, so record it
                // like the sibling unwind arms do.
                if let Err(detach_err) =
                    crate::iommu::detach_and_deprogram_device(iommu_did, bdf)
                {
                    crate::serial_println!(
                        "[CAP] dma attach residue: detach {detach_err:?} at bdf={bdf:?}"
                    );
                }
                crate::iommu::unprogram_irte_for_attach(irte_lease);
                // m-34-1: a released-then-failed attach parks the device
                // in the blocked domain; the handoff entry still stamped
                // with the retired DID would let SYS_VIRTIO_DMA_MAP plant
                // guest IOVAs into a dead capless SLPT ledger. Parked =
                // denied -- clear the stamp (the Some-check in
                // `dma_map_and_record` refuses on None). Scoped to
                // `released_held`: an attach failure with no release kept
                // the stamp's target live (or never stamped).
                if released_held {
                    let _ = crate::virtio::handoff::clear_iommu_domain_for_bdf(bdf);
                }
                unwind_issuance(device_id, domain_token);
                return Err(map_iommu_error(err));
            }

            // Bookkeeping LAST -- the DID stamp and the attachment record are
            // the observable evidence of a completed hardware program. A
            // failure here unwinds the hardware leg too, so the record and
            // the context entry never diverge.
            let domain = self
                .dma_domain_object_mut(domain_id)
                .ok_or(DmaDomainError::CapSpace("DmaDomain object missing"))?;
            let recorded = (|domain: &mut DmaDomainObject| {
                domain.bind_iommu_did(iommu_did.0)?;
                domain
                    .attached_devices
                    .push(attachment_token)
                    .map_err(|_| {
                        DmaDomainError::RegistryFull("attached device registry full")
                    })?;
                domain.lifecycle = crate::dma_domain::DmaDomainLifecycle::Active;
                Ok::<(), DmaDomainError>(())
            })(domain);
            if let Err(err) = recorded {
                // F-SD-6 (corr-w25-space-doors): the detach result was
                // discarded -- a failed revert leaves the context
                // programmed behind a refused commit, so record it
                // like the sibling unwind arms do.
                if let Err(detach_err) =
                    crate::iommu::detach_and_deprogram_device(iommu_did, bdf)
                {
                    crate::serial_println!(
                        "[CAP] dma attach residue: detach {detach_err:?} at bdf={bdf:?}"
                    );
                }
                unwind_issuance(device_id, domain_token);
                return Err(err);
            }
            Ok(())
        }

        #[cfg(all(
            not(test),
            not(all(
                feature = "iommu-program",
                feature = "virtio",
                feature = "r02b-i1-logical-topology"
            ))
        ))]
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

            // The same lifecycle gate the production arm carries --
            // `Created`/`Active` attach; teardown-side terminals refuse.
            let domain = self
                .dma_domain_object(domain_id)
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

            let device_cap = self
                .lookup_slot_cap(root_cnode_id, device_cptr)
                .ok_or(DmaDomainError::CapSpace("no device cap at cptr"))?;
            if device_cap.cap_type != CapType::VirtioDevice {
                return Err(DmaDomainError::InvalidArgument(
                    "device cap is not a VirtioDevice",
                ));
            }
            // F-VIO-1 residue: a handle whose slot was freed and reused names a
            // different device -- refuse it (see `virtio_handle_names_live_entry`).
            if !virtio_handle_names_live_entry(&device_cap) {
                return Err(DmaDomainError::InvalidState(
                    "VirtioDevice handle is stale (slot reused)",
                ));
            }
            if !device_cap.has_right(CapRights::READ) {
                return Err(DmaDomainError::NoAuthority);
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
            let (input, covering_ir) = {
                // B1 host tests may install a synthetic device tree directly
                // (see `B1_TEST_DEVICE_TREE`) because `PHASE2_STATE` is a
                // one-shot `spin::Once` shared with unrelated phase-2 tests.
                let test_tree = B1_TEST_DEVICE_TREE.lock();
                let tree = test_tree
                    .as_deref()
                    .or_else(|| PHASE2_STATE.get().map(|s| &s.device_tree));
                let (coverage, iommu_unit, rmrr_covered) = match tree {
                    Some(tree) => {
                        let coverage = resolve_protection(tree, &device_id);
                        let iommu_unit = tree.resolve_device_iommu(&device_id);
                        // R0.7 25.7 (P25-R7): firmware RMRR deny entries are
                        // part of the same inventory snapshot the coverage
                        // verdict reads.
                        let rmrr_covered = tree.rmrr_covers(&device_id);
                        (coverage, iommu_unit, rmrr_covered)
                    }
                    None => (DeviceProtection::Blocked, None, false),
                };
                // R0.7 25.8 (P25-R5): the covering unit's published IR
                // state -- the gate's §5.1 evidence.
                let covering_ir = tree.and_then(|tree| {
                    iommu_unit.and_then(|id| tree.iommu_unit(id)).map(|u| u.ir())
                });
                let input = IommuAssignmentInput {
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
                    rmrr_covered,
                    // DQ-25-6: no backend programs identity mappings in this
                    // phase, so no caller requests the P25-R7 escape hatch.
                    identity_map_policy: false,
                };
                (input, covering_ir)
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

            // §5.1 (R0.7 25.8, P25-R5): the gate is re-pointed from the
            // honest-absent refusal to the covering unit's *published* IR
            // state -- attach proceeds only when the unit has IR enabled
            // AND the device's source-id IRTE is programmed. Absent
            // support, an unenabled unit, or a missing/mismatched entry
            // all stay fail-closed `UnsupportedBackend`.
            let source_id = crate::iommu::intel_encoding::vtd_source_id(
                pci_bdf.bus(),
                pci_bdf.device(),
                pci_bdf.function(),
            );
            match covering_ir {
                Some(ir) => match ir.attach_verdict(source_id) {
                    Ok(()) => Ok(()),
                    Err(crate::platform::device_tree::IrAttachDeny::NotEnabled) => {
                        Err(DmaDomainError::UnsupportedBackend(
                            "interrupt remapping is a precondition for device assignment and the covering unit has not enabled IR",
                        ))
                    }
                    Err(crate::platform::device_tree::IrAttachDeny::SourceIdNotProgrammed) => {
                        Err(DmaDomainError::UnsupportedBackend(
                            "interrupt remapping is a precondition for device assignment and the device source-id is not in the unit's IR table",
                        ))
                    }
                },
                None => Err(DmaDomainError::UnsupportedBackend(
                    "interrupt remapping is a precondition for device assignment and no covering unit publishes IR state",
                )),
            }
        }
    }

    /// R0.6 §6.6: `SYS_DMA_DETACH_DEVICE(domain_cptr, device_cptr)`.
    ///
    /// Requires `WRITE` on the `DmaDomain` cap and the matching
    /// `VirtioDevice` cap.  The device must already be recorded as attached.
    /// R0.7 25.10 lands the
    /// `iommu-program`+`virtio`+`r02b-i1-logical-topology` production arm
    /// (the broker exists only under the topology feature): quiesce +
    /// context-clear → IRTE drop → domain-scoped invalidate →
    /// bookkeeping removal, hardware strictly before the record moves so a
    /// mid-detach fault still resolves a live DID→domain binding. The
    /// `iommu_domain` stamp is never cleared -- one domain ↔ one DID.
    /// Builds without the feature chain (and the host arm without
    /// `iommu-program`) keep the fail-closed `UnsupportedBackend` refusal.
    pub(crate) fn dma_domain_detach_device(
        &mut self,
        root_cnode: ObjectHandle,
        domain_cptr: u64,
        device_cptr: u64,
    ) -> Result<(), DmaDomainError> {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(DmaDomainError::CapSpace("CSpace root is dead or recycled"));
        }
        let root_cnode_id = root_cnode.id;

        #[cfg(all(
            not(test),
            feature = "iommu-program",
            feature = "virtio",
            feature = "r02b-i1-logical-topology"
        ))]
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
            // F-VIO-1 residue: a handle whose slot was freed and reused names a
            // different device -- refuse it (see `virtio_handle_names_live_entry`).
            if !virtio_handle_names_live_entry(&device_cap) {
                return Err(DmaDomainError::InvalidState(
                    "VirtioDevice handle is stale (slot reused)",
                ));
            }
            if !device_cap.has_right(CapRights::READ) {
                return Err(DmaDomainError::NoAuthority);
            }

            let (bdf, device_id) = {
                let Some(inner) = crate::virtio::handoff::with_entry(
                    device_cap.object_ref,
                    |entry| {
                        if !entry.active {
                            return None;
                        }
                        let bdf = entry.bdf;
                        let pci_bdf =
                            PciBdf::new(bdf.segment, bdf.bus, bdf.device, bdf.function).ok()?;
                        Some((bdf, DeviceId::Pci(pci_bdf)))
                    },
                ) else {
                    return Err(DmaDomainError::InvalidState("VirtioDevice entry not found"));
                };
                inner.ok_or(DmaDomainError::InvalidState(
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
            // generation)-scoped -- a record minted against a previous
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

            // R0.7 25.10: the recorded attachment implies a materialized
            // DID -- a record without one is a kernel-state inconsistency
            // and stays fail-closed.
            let iommu_did = domain.iommu_domain.ok_or(DmaDomainError::InvalidState(
                "attachment record carries no IOMMU domain binding",
            ))?;

            // §6.6 order (hardware strictly before bookkeeping): the
            // re-point + IRTE drop + domain-scoped invalidate must complete
            // before the record moves -- a fault landing mid-detach still
            // resolves a live DID→domain binding via
            // `dma_domain_by_iommu_did`.
            dma_detach_repoint_proven(bdf, iommu_did)?;
            domain.attached_devices.remove(pos);
            if let Some(broker) = PHASE2_BROKER.lock().as_mut() {
                // F-10: the clear is scoped to this domain's live
                // broker token -- a stale or foreign domain cannot
                // re-arm the device's issuance.
                let _ = broker.clear_dma_attachment(device_id, domain_token);
            }
            Ok(())
        }

        #[cfg(all(
            not(test),
            not(all(
                feature = "iommu-program",
                feature = "virtio",
                feature = "r02b-i1-logical-topology"
            ))
        ))]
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
            // F-VIO-1 residue: a handle whose slot was freed and reused names a
            // different device -- refuse it (see `virtio_handle_names_live_entry`).
            if !virtio_handle_names_live_entry(&device_cap) {
                return Err(DmaDomainError::InvalidState(
                    "VirtioDevice handle is stale (slot reused)",
                ));
            }
            if !device_cap.has_right(CapRights::READ) {
                return Err(DmaDomainError::NoAuthority);
            }

            let (bdf, device_id) = {
                let Some(inner) =
                    crate::virtio::handoff::with_entry(device_cap.object_ref, |entry| {
                        if !entry.active {
                            return None;
                        }
                        let bdf = entry.bdf;
                        let pci_bdf =
                            PciBdf::new(bdf.segment, bdf.bus, bdf.device, bdf.function).ok()?;
                        Some((bdf, DeviceId::Pci(pci_bdf)))
                    })
                else {
                    return Err(DmaDomainError::InvalidState("VirtioDevice entry not found"));
                };
                inner.ok_or(DmaDomainError::InvalidState(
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
            // generation)-scoped -- a record minted against a previous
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
            // IOTLB-flush proof -- the recorded attachment and the
            // broker's claim are the only authoritative evidence, so
            // detach MUST refuse. The bookkeeping mutation lives
            // exclusively in the `iommu-program` arm, behind the
            // re-point proof. A-18-c: `attached_devices` has no
            // production writer, so this cfg(test) body is reachable
            // only in host tests -- the polarity is closed NOW so that
            // moving this gate into a production attach path cannot
            // reintroduce the fail-open default.
            #[cfg(not(feature = "iommu-program"))]
            {
                let _ = pos;
                let _ = domain_id;
                let _ = bdf;
                return Err(DmaDomainError::UnsupportedBackend(
                    "device detach requires a programmable IOMMU backend \
                     (iommu-program) -- no DTE/context re-point proof exists",
                ));
            }

            #[cfg(feature = "iommu-program")]
            {
                // 25.10: the hardware leg is real now -- the record must
                // stay authoritative until hardware state is proven, so
                // the mutation stays strictly behind the `?`.
                let iommu_did = domain.iommu_domain.ok_or(DmaDomainError::InvalidState(
                    "attachment record carries no IOMMU domain binding",
                ))?;
                dma_detach_repoint_proven(bdf, iommu_did)?;
                domain.attached_devices.remove(pos);
                if let Some(broker) = PHASE2_BROKER.lock().as_mut() {
                    // F-10: the clear is scoped to this domain's live
                    // broker token -- a stale or foreign domain cannot
                    // re-arm the device's issuance.
                    let _ = broker.clear_dma_attachment(device_id, domain_token);
                }
                Ok(())
            }
        }
    }

    /// `SYS_VCPU_CREATE` -- §2.1 `Vcpu::create` requiring `WRITE` on the
    /// `Vm` cap (policy note). The vCPU lands in the `Vm`'s `vcpu_table`
    /// (insertion order = creation order) and its cap is a CDT child of
    /// the `Vm` cap's node. Returns the table index.
    pub(crate) fn vcpu_create(
        &mut self,
        root_cnode: ObjectHandle,
        vm_cptr: u64,
        dest_cnode_cptr: u64,
        dest_slot: usize,
    ) -> Result<u64, VmmError> {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(VmmError::CapSpace("CSpace root is dead or recycled"));
        }
        let root_cnode_id = root_cnode.id;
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
        // VmcbPage+ASID -- allocation failure leaves nothing behind).
        // F-SD-1 (corr-w25-space-doors): the CDT child node (§1.4)
        // derives LAST, immediately before the install -- the
        // RegistryFull/provision/alloc arms below can no longer leak a
        // stamped edge (the F-CLR-REV-1 mechanism on the pre-insert arms).
        let table_slot = {
            let vm = self.vm_object(vm_id).ok_or(VmmError::VmNotFound)?;
            vm.vcpu_table
                .iter()
                .position(Option::is_none)
                .ok_or(VmmError::VcpuTableFull)?
        };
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
            latch: spin::Mutex::new(VcpuLatch::new()),
            last_cpu: None,
            ever_entered: false,
            staged_msr_intercepts: heapless::Vec::new(),
            staged_io_intercepts: heapless::Vec::new(),
            staged_inject: None,
            staged_inject_tail: heapless::Vec::new(),
            staged_inject_code: None,
            staged_inject_age: 0,
            last_exit_hlt: false,
            reported_exception: None,
            reported_pf_qual: None,
            pause_pending: false,
            wait_sipi: false,
            init_pending: false,
            kick_pending: core::sync::atomic::AtomicBool::new(false),
            dying_mirror: core::sync::atomic::AtomicBool::new(false),
            resident_cpu: core::sync::atomic::AtomicU8::new(vm::VCPU_RESIDENT_NONE),
            backend_state,
        })?;
        let vcpu_id = vcpu_handle.id;

        // F-SD-1 (corr-w25-space-doors): the CDT child derives after
        // every fallible arm above. A derive refusal frees the allocated
        // registry object exactly like the insert arm below -- the
        // dropped object retires the provisioned pages via Drop.
        let (cdt_node, cdt_gen) = match Self::derive_cdt_node(vm_cap.cdt_node, vm_cap.cdt_gen)
            .map_err(VmmError::CapSpace)
        {
            Ok(edge) => edge,
            Err(err) => {
                self.vcpus[(vcpu_id - 1) as usize].object = None;
                return Err(err);
            }
        };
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
            .insert_cap_slot(dest_cnode_cap.object_ref, dest_slot, vcpu_cap)
            .map_err(VmmError::CapSpace)
        {
            // F-CLR-REV-1: release the derived edge first -- the
            // registry rollback below frees objects, never CDT nodes.
            CDT.lock().revoke(cdt_node);
            // Roll back the registry slot -- the dropped object frees any
            // provisioned pages via Drop.
            self.vcpus[(vcpu_id - 1) as usize].object = None;
            return Err(err);
        }
        self.vms[(vm_id - 1) as usize]
            .object
            .as_mut()
            .expect("vm object resolved above")
            .vcpu_table[table_slot] = Some(vcpu_id);
        #[cfg(feature = "guest-apic-bus")]
        { self.vm_object_mut(vm_id).expect("owning VM").guest_apic.lock().populated |= 1 << table_slot; }
        Ok(table_slot as u64)
    }

    /// `SYS_VM_DERIVE_GMEM` -- §1.4: installs the `Vm`'s `GuestMemory` cap
    /// as a CDT child of the `Vm` cap's node (the §9.8 ancestry invariant
    /// by construction). Requires `GRANT` on the `Vm` cap -- deriving a
    /// cap is delegation, consistent with every other derive path.
    pub(crate) fn vm_derive_gmem(
        &mut self,
        root_cnode: ObjectHandle,
        vm_cptr: u64,
        dest_cnode_cptr: u64,
        dest_slot: usize,
    ) -> Result<(), VmmError> {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(VmmError::CapSpace("CSpace root is dead or recycled"));
        }
        let root_cnode_id = root_cnode.id;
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

        let (cdt_node, cdt_gen) =
            Self::derive_cdt_node(vm_cap.cdt_node, vm_cap.cdt_gen).map_err(VmmError::CapSpace)?;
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
        if let Err(err) = self
            .insert_cap_slot(dest_cnode_cap.object_ref, dest_slot, gmem_cap)
            .map_err(VmmError::CapSpace)
        {
            // F-CLR-REV-1: the GuestMemory object is the Vm's own -- only
            // the freshly derived edge needs the unwind.
            CDT.lock().revoke(cdt_node);
            return Err(err);
        }
        Ok(())
    }

    /// `SYS_GMEM_MAP` -- §2.3: map one 4 KiB `Frame` backing page into the
    /// guest-physical address space. Requires `WRITE` on both the
    /// `GuestMemory` cap and the backing `Frame` cap (policy-note
    /// double-check), plus the `SYS_FRAME_MAP` share rule: a frame owned
    /// by another CSpace root maps only when the delivered cap carries
    /// `REVOKE`. The root pointer (EPTP/N_CR3) is written at run time.
    pub(crate) fn gmem_map(
        &mut self,
        root_cnode: ObjectHandle,
        gmem_cptr: u64,
        frame_cptr: u64,
        gpa: u64,
        perms: u8,
    ) -> Result<(), VmmError> {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(VmmError::CapSpace("CSpace root is dead or recycled"));
        }
        let root_cnode_id = root_cnode.id;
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
        // W4 (KI-2): a 2 MiB frame commits one PD-PS leaf of its own
        // granularity -- the guest-RAM zero legs mint at the pool's huge
        // shape so a 52 MiB guest cannot cost a CDT node per 4 KiB
        // page (the arena's first honest bound). The 4 KiB path is
        // unchanged.
        let frame_size_bits = frame.size_bits();
        if frame_size_bits != crate::syscall::FRAME_OBJECT_SIZE_BITS_4K
            && frame_size_bits != crate::syscall::FRAME_OBJECT_SIZE_BITS_2M
        {
            return Err(VmmError::InvalidArgument(
                "frame size must be 4 KiB or 2 MiB",
            ));
        }
        // The `SYS_FRAME_MAP` share rule (syscall/mod.rs): a frame owned
        // by another CSpace root maps only when the delivered cap carries
        // `REVOKE` -- `WRITE` alone is not share authority.
        if frame.owner_cspace_root() != root_cnode && !frame_cap.has_right(CapRights::REVOKE) {
            return Err(VmmError::CapSpace(
                "frame mapping across CSpace roots requires REVOKE share right",
            ));
        }
        let hpa = frame.phys_base();

        // F-VMM-1-1: canonical bound at the door -- a gpa at/above the
        // architectural guest-phys limit aliases the low NPT/EPT space;
        // refuse typed, never mask the high bits.
        vm::gpa_within_limit(gpa)?;
        if frame_size_bits == crate::syscall::FRAME_OBJECT_SIZE_BITS_2M {
            // Same both-ends leaf-alignment gate `map_iomem` carries:
            // a misaligned huge map fails typed, never silently splits.
            let leaf_len = 1u64 << crate::syscall::FRAME_OBJECT_SIZE_BITS_2M;
            if (gpa & (leaf_len - 1)) != 0 || (hpa.as_u64() & (leaf_len - 1)) != 0 {
                return Err(VmmError::InvalidGpa);
            }
            vm::gpa_range_within_limit(gpa, leaf_len)?;
        }
        let gmem = self
            .gmem_object_mut(gmem_cap.object_ref)
            .ok_or(VmmError::GmemNotFound)?;
        if frame_size_bits == crate::syscall::FRAME_OBJECT_SIZE_BITS_2M {
            gmem.map_range_typed(
                gpa,
                hpa,
                1 << (crate::syscall::FRAME_OBJECT_SIZE_BITS_2M - 12),
                perms,
                false,
                crate::syscall::FRAME_OBJECT_SIZE_BITS_2M,
            )
        } else {
            gmem.map_4k(gpa, hpa, perms)
        }
    }

    /// A-32-1 (row 74) `SYS_GMEM_MAP_IOMEM` -- map ONE claim-minted
    /// `IoMem` chunk into the guest as a **UC leaf** of the object's
    /// own granularity (NPT PWT|PCD / EPT MT=UC; `perms` may be any
    /// non-zero `GMAP_PERM_READ|WRITE` subset, EXEC refused inside
    /// `map_iomem`).
    ///
    /// Gates beyond the `gmem_map` baseline: the IoMem cap must carry
    /// WRITE and a live CDT node, the frame's `owner_cspace_root` must
    /// equal the caller's CSpace root (the claim's OwningRoot -- CDT
    /// liveness of the cap is the live claim generation), and P32-R7
    /// exclusivity: any live tracker interval overlapping the object's
    /// whole hpa extent under ANY GuestMemory -- including a same-gmem
    /// alias -- is a typed refusal. `SYS_GMEM_UNMAP(gpa)` removes the
    /// covering leaf at any granularity and `unmap_frame_translations`
    /// already covers the hpa on frame death.
    ///
    /// A-38-1: the object's `size_bits` selects the leaf level -- 12
    /// (PT), 21 (PD-PS), 30 (PDPTE-PS) -- installed only where the
    /// object's phys base and the guest GPA are BOTH leaf-aligned;
    /// anything else is a typed refusal, never a silent split.
    pub(crate) fn gmem_map_iomem(
        &mut self,
        root_cnode: ObjectHandle,
        gmem_cptr: u64,
        iomem_cptr: u64,
        gpa: u64,
        perms: u8,
    ) -> Result<(), VmmError> {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(VmmError::CapSpace("CSpace root is dead or recycled"));
        }
        let root_cnode_id = root_cnode.id;
        let gmem_cap = self
            .lookup_slot_cap(root_cnode_id, gmem_cptr)
            .ok_or(VmmError::GmemNotFound)?;
        if gmem_cap.cap_type != CapType::GuestMemory || !gmem_cap.has_right(CapRights::WRITE) {
            return Err(VmmError::CapSpace("guest-memory cap missing WRITE"));
        }
        Self::require_valid_cdt(&gmem_cap)?;

        let iomem_cap = self
            .lookup_slot_cap(root_cnode_id, iomem_cptr)
            .ok_or(VmmError::CapSpace("iomem cap not found"))?;
        if iomem_cap.cap_type != CapType::IoMem || !iomem_cap.has_right(CapRights::WRITE) {
            return Err(VmmError::CapSpace("iomem cap missing WRITE"));
        }
        Self::require_valid_cdt(&iomem_cap)?;
        if !self.cap_names_live_object(&iomem_cap) {
            return Err(VmmError::CapSpace("iomem cap is stale"));
        }

        let frame = self
            .frame_object(iomem_cap.object_ref)
            .ok_or(VmmError::CapSpace("iomem object not found"))?;
        let size_bits = frame.size_bits();
        if !veridian_shared::ddenv::IOMEM_CHUNK_SIZE_BITS.contains(&size_bits) {
            return Err(VmmError::InvalidArgument(
                "iomem map serves leaf granules {12,21,30} only",
            ));
        }
        // The claim mints the IoMem object with `owner_cspace_root =
        // target_root` -- the caller's root must BE that owner.
        if frame.owner_cspace_root() != root_cnode {
            return Err(VmmError::CapSpace("iomem object owned by a different CSpace root"));
        }
        let hpa = frame.phys_base();
        let hpa_end = hpa
            .as_u64()
            .checked_add(1u64 << size_bits)
            .ok_or(VmmError::InvalidMapping("iomem extent overflows address space"))?;

        // P32-R7: one IoMem extent ↔ at most one GuestMemory. A live
        // interval overlapping ANY part of the object's hpa extent
        // under ANY gmem refuses the map; unmap clears exclusivity
        // automatically.
        if self.gmems.iter().any(|slot| {
            slot.object.as_ref().is_some_and(|g| {
                g.mappings
                    .iter()
                    .any(|iv| iv.hpa_base < hpa_end && hpa.as_u64() < iv.hpa_end())
            })
        }) {
            return Err(VmmError::InvalidMapping("iomem extent already guest-mapped"));
        }

        // F-VMM-1-1: canonical bound at the door -- the leaf's gpa base
        // must sit below the architectural guest-phys limit (the
        // record-layer belt bounds the leaf's whole extent).
        vm::gpa_within_limit(gpa)?;
        let gmem = self
            .gmem_object_mut(gmem_cap.object_ref)
            .ok_or(VmmError::GmemNotFound)?;
        gmem.map_iomem(gpa, hpa, size_bits, perms)
    }

    /// A-D1-1 `SYS_SHAREDFRAME_DERIVE` -- mint a GPA-scoped `SharedFrame`
    /// window cap as a CDT child of a GRANT-held `GuestMemory` cap (the
    /// legitimate creation path the deferred spec requires). The window
    /// must lie wholly inside the bound gmem's CURRENT committed
    /// coverage -- guest-RAM or claim-minted UC/IoMem intervals (A-D1-7);
    /// no HPA is pinned: resolution happens per page at
    /// `SYS_SHAREDFRAME_MAP` against whatever the gmem's interval table
    /// maps then. `len_pages` is bounded by `SHAREDFRAME_MAX_PAGES`; the
    /// derived cap's rights are the A-19-4 child mask --
    /// `created_cap_rights(SharedFrame, src_cap.rights)` -- so a
    /// READ-only source cap yields a READ-only window.
    ///
    /// A-D1-6: the source cptr also admits a GRANT-held `SharedFrame`
    /// cap -- a window delegates a sub-window to its own delegatee. The
    /// child span is confined inside the parent window's
    /// `[gpa_base, gpa_end)`, re-binds the parent's bound gmem verbatim
    /// (generation-exact -- a recycled gmem refuses even while the
    /// parent window itself stays live), and re-checks the bound
    /// gmem's CURRENT committed coverage. The CDT edge hangs off the
    /// parent window cap, so revocation cascades gmem → window →
    /// nested window; the child's rights are the same child mask over
    /// the parent's rights.
    pub(crate) fn sharedframe_derive(
        &mut self,
        root_cnode: ObjectHandle,
        src_cptr: u64,
        dest_cnode_cptr: u64,
        dest_slot: usize,
        gpa_base: u64,
        len_pages: u64,
    ) -> Result<(), VmmError> {
        // F-SD-1 (corr-w25-space-doors): the authority prologue moved
        // into `sharedframe_derive_check` so the install sequence --
        // alloc, THEN the CDT derive, THEN the slot insert -- sits
        // contiguous under the door: no fallible arm stands between
        // the stamped edge and the slot, and a derive refusal frees
        // the allocated registry object exactly like the insert arm
        // below (the edge names the parent cap only, so it needs no
        // object handle). A-D1-6: on the nested leg the edge hangs
        // off the parent window cap -- revocation of the parent
        // window sweeps every window derived from it.
        let (root_cnode_id, src_cap, gmem_handle, parent_handle, dest_cnode_cap) = self
            .sharedframe_derive_check(
                root_cnode,
                src_cptr,
                dest_cnode_cptr,
                dest_slot,
                gpa_base,
                len_pages,
            )?;
        let _ = root_cnode_id;
        let handle = self
            .alloc_sharedframe(SharedFrameObject::new(
                gmem_handle.id,
                gmem_handle.generation,
                gpa_base,
                len_pages as u32,
                root_cnode,
                parent_handle,
            ))
            .map_err(VmmError::CapSpace)?;
        let (cdt_node, cdt_gen) = match Self::derive_cdt_node(src_cap.cdt_node, src_cap.cdt_gen)
            .map_err(VmmError::CapSpace)
        {
            Ok(edge) => edge,
            Err(err) => {
                self.shared_frames[(handle.id - 1) as usize].object = None;
                return Err(err);
            }
        };
        let mut sf_cap = Capability::for_object(
            CapType::SharedFrame,
            created_cap_rights(CapType::SharedFrame, src_cap.rights),
            handle,
        );
        sf_cap.cdt_node = cdt_node;
        sf_cap.cdt_gen = cdt_gen;
        if let Err(err) = self
            .insert_cap_slot(dest_cnode_cap.object_ref, dest_slot, sf_cap)
            .map_err(VmmError::CapSpace)
        {
            // F-CLR-REV-1: the derived edge AND the window object minted
            // for this derive both unwind -- the sibling doors' registry
            // rollback shape (`shared_frames` had no rollback at all).
            CDT.lock().revoke(cdt_node);
            self.shared_frames[(handle.id - 1) as usize].object = None;
            return Err(err);
        }
        Ok(())
    }

    /// F-SD-1 helper (corr-w25-space-doors): `sharedframe_derive`'s
    /// authority prologue, extracted verbatim -- same checks, same
    /// order -- so the door's install sequence stands contiguous and
    /// every Err leg the prologue refuses sees neither a stamped edge
    /// nor an allocated object. Returns the validated inputs the
    /// install tail consumes: `(root cnode id, src cap, bound gmem
    /// handle, parent window handle, dest cnode cap)`.
    fn sharedframe_derive_check(
        &mut self,
        root_cnode: ObjectHandle,
        src_cptr: u64,
        dest_cnode_cptr: u64,
        dest_slot: usize,
        gpa_base: u64,
        len_pages: u64,
    ) -> Result<
        (
            u64,
            Capability,
            ObjectHandle,
            Option<ObjectHandle>,
            Capability,
        ),
        VmmError,
    > {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(VmmError::CapSpace("CSpace root is dead or recycled"));
        }
        let root_cnode_id = root_cnode.id;
        let src_cap = self
            .lookup_slot_cap(root_cnode_id, src_cptr)
            .ok_or(VmmError::CapSpace("shared-frame src cap not found"))?;
        if !matches!(src_cap.cap_type, CapType::GuestMemory | CapType::SharedFrame)
            || !src_cap.has_right(CapRights::GRANT)
        {
            return Err(VmmError::CapSpace(
                "shared-frame derive requires a GuestMemory or SharedFrame cap with GRANT",
            ));
        }
        Self::require_valid_cdt(&src_cap)?;
        if !self.cap_names_live_object(&src_cap) {
            return Err(VmmError::CapSpace("shared-frame derive source cap is stale"));
        }

        // A-D1-6: the source cap names the window's binding -- a
        // GuestMemory cap binds that gmem directly; a SharedFrame cap
        // re-binds the parent's bound gmem verbatim and confines the
        // child window inside the parent's span.
        let (gmem_handle, parent_span, parent_handle) = if src_cap.cap_type == CapType::SharedFrame {
            let parent = self
                .sharedframe_object(src_cap.object_ref)
                .ok_or(VmmError::CapSpace("shared-frame parent window is stale"))?;
            (
                parent.gmem_handle(),
                Some((parent.gpa_base(), parent.gpa_end())),
                // A-D1-8: the child records the exact parent instance
                // it was derived under -- the chain a parent-scoped
                // narrowing walks (generation-exact, so a recycled
                // ancestor slot can never masquerade as it).
                Some(ObjectHandle {
                    id: src_cap.object_ref,
                    generation: src_cap.object_gen,
                }),
            )
        } else {
            (
                ObjectHandle {
                    id: src_cap.object_ref,
                    generation: src_cap.object_gen,
                },
                None,
                None,
            )
        };
        // The bound gmem must be live -- the same generation-exact
        // consult the map door carries. On the GuestMemory leg this is
        // already implied by the source cap's liveness; on the nested
        // leg a parent window can outlive a recycled gmem.
        if !self.slot_matches_handle(CapType::GuestMemory, gmem_handle) {
            return Err(VmmError::GmemNotFound);
        }

        // F-VMM-1-1: same canonical gpa bound the map doors carry --
        // page-aligned base, nonzero bounded length, range inside the
        // architectural guest-phys limit.
        if gpa_base & 0xFFF != 0 {
            return Err(VmmError::InvalidGpa);
        }
        if len_pages == 0 || len_pages > SHAREDFRAME_MAX_PAGES as u64 {
            return Err(VmmError::InvalidArgument(
                "shared-frame window length out of range",
            ));
        }
        vm::gpa_range_within_limit(gpa_base, len_pages * 4096)?;

        // A-D1-6: a nested window is confined inside its parent's
        // span -- delegation narrows, never widens.
        if let Some((parent_base, parent_end)) = parent_span {
            if gpa_base < parent_base || gpa_base + len_pages * 4096 > parent_end {
                return Err(VmmError::InvalidMapping(
                    "nested shared-frame window escapes the parent window's span",
                ));
            }
        }

        // The window must sit inside the bound gmem's committed
        // coverage -- every 4 KiB page of the span must be backed by a
        // committed interval NOW, of either class: a non-UC interval is
        // committed guest RAM, a UC interval is a claim-minted IoMem
        // leaf (A-D1-7 -- UC-covered spans now derive, and one window may
        // mix both classes; the per-page memory type is decided at map
        // time). A hole still derives a window that could only fail at
        // map time. Bounded: <=524288 pages × interval count.
        let Some(gmem) = self.gmem_object(gmem_handle.id) else {
            return Err(VmmError::GmemNotFound);
        };
        for page in 0..len_pages {
            let gpa = gpa_base + page * 4096;
            let covered = gmem.mappings.iter().any(|iv| iv.covers_gpa(gpa));
            if !covered {
                return Err(VmmError::InvalidMapping(
                    "shared-frame window is not covered by committed guest memory",
                ));
            }
        }

        let dest_cnode_cap = self
            .resolve_dest_cnode(root_cnode_id, dest_cnode_cptr)
            .map_err(VmmError::CapSpace)?;
        self.destination_slot_is_empty(dest_cnode_cap.object_ref, dest_slot)
            .map_err(VmmError::CapSpace)?;
        Ok((
            root_cnode_id,
            src_cap,
            gmem_handle,
            parent_handle,
            dest_cnode_cap,
        ))
    }

    /// A-D1-1 `SYS_SHAREDFRAME_MAP` -- install one page of the window into
    /// a user VSpace. The sf cap must be live with `READ` (+ `WRITE` when
    /// the installed PTE maps writable); `EXECUTE` flags refuse outright
    /// (a SharedFrame never installs executable translations -- the right
    /// is absent from the family mask). The target vspace is decoded by
    /// the door (rsi==0 → the caller's own; otherwise the usual
    /// own-or-TCB-WRITE rule) and re-checked `Registered` inside this
    /// hold -- the same serializing hold `destroy_vspace` takes, so the
    /// root cannot tombstone mid-map.
    ///
    /// Backing resolution is at map time: the page's gpa resolves through
    /// the bound gmem's CURRENT interval table to an HPA, which must be
    /// the `phys_base` of a live frame-registry object (`Frame` and
    /// `IoMem` share `TableId::Frame`, so a claim-minted UC page resolves
    /// to its IoMem object unchanged -- A-D1-7). The default leg takes a
    /// live 4 KiB object; A-D1-2's `SHAREDFRAME_MAP_HUGE` leg takes a
    /// live 2 MiB object whose whole 512-page extent resolves
    /// contiguously inside the window under ONE memory type (a RAM/UC
    /// mix refuses -- one PS leaf carries one cache attribute), and
    /// A-D1-5's `SHAREDFRAME_MAP_1G` leg composes the same consults at
    /// 262144 pages into a live 1 GiB object (a UC gigantic install
    /// arms `PAT_LARGE` exactly like the 2 MiB leg -- bit 12 is the PAT
    /// index select on every PS leaf). A UC install on a DMA-bound
    /// window refuses -- A-D1-7's claim-ledger design covers guest-RAM
    /// rows only. The
    /// commit writes BOTH bookkeeping records inside the hold: a
    /// `FrameMapping` on the backing frame (so `unmap_frame_translations`
    /// tears the PTE down if the frame dies) and a `SharedInstall` on
    /// the window (so `SYS_SHAREDFRAME_UNMAP` / `free_sharedframe` sweep
    /// it). Returns the installed HPA.
    pub(crate) fn sharedframe_map(
        &mut self,
        root_cnode: ObjectHandle,
        sf_cptr: u64,
        target_vspace: PhysAddr,
        user_vaddr: u64,
        page_index: u64,
        map_flags: u64,
    ) -> Result<u64, VmmError> {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(VmmError::CapSpace("CSpace root is dead or recycled"));
        }
        let sf_cap = self
            .lookup_slot_cap(root_cnode.id, sf_cptr)
            .ok_or(VmmError::InvalidArgument("shared-frame cap not found"))?;
        if sf_cap.cap_type != CapType::SharedFrame || !sf_cap.has_right(CapRights::READ) {
            return Err(VmmError::CapSpace("shared-frame cap missing READ"));
        }
        Self::require_valid_cdt(&sf_cap)?;
        if !self.cap_names_live_object(&sf_cap) {
            return Err(VmmError::CapSpace("shared-frame cap is stale"));
        }
        // A-D1-2: the door's flag alphabet is the shared FRAME_MAP_*
        // bits plus its own SHAREDFRAME_MAP_HUGE -- deliberately not in
        // FRAME_MAP_KNOWN_BITS so sibling doors keep refusing bit 3.
        // A-D1-5: SHAREDFRAME_MAP_1G (bit 4) joins the same
        // door-scoped alphabet -- sibling doors keep refusing it too.
        if (map_flags
            & !(crate::syscall::FRAME_MAP_KNOWN_BITS
                | crate::syscall::SHAREDFRAME_MAP_HUGE
                | crate::syscall::SHAREDFRAME_MAP_1G))
            != 0
        {
            return Err(VmmError::InvalidArgument("unknown map flags"));
        }
        if (map_flags & crate::syscall::FRAME_MAP_EXEC) != 0 {
            return Err(VmmError::InvalidArgument(
                "shared-frame installs are never executable",
            ));
        }
        if (map_flags & crate::syscall::FRAME_MAP_WRITE) != 0
            && !sf_cap.has_right(CapRights::WRITE)
        {
            return Err(VmmError::CapSpace(
                "shared-frame writable install requires WRITE on the cap",
            ));
        }
        let huge = (map_flags & crate::syscall::SHAREDFRAME_MAP_HUGE) != 0;
        let gigantic = (map_flags & crate::syscall::SHAREDFRAME_MAP_1G) != 0;
        // A-D1-5: the two leaf-size flags are mutually exclusive -- a
        // caller naming both asked for two different leaves over one
        // extent, so the combination refuses like every other
        // inconsistent flag shape.
        if huge && gigantic {
            return Err(VmmError::InvalidArgument(
                "shared-frame leaf size flags are mutually exclusive",
            ));
        }
        const HUGE_PAGES: u64 = crate::mm::address::HUGE_PAGE_SIZE / 4096;
        const GIGANTIC_PAGES: u64 = crate::mm::address::GIGANTIC_PAGE_SIZE / 4096;
        let leaf_pages = if gigantic {
            GIGANTIC_PAGES
        } else if huge {
            HUGE_PAGES
        } else {
            1
        };
        let leaf_size = if gigantic {
            crate::mm::address::GIGANTIC_PAGE_SIZE
        } else if huge {
            crate::mm::address::HUGE_PAGE_SIZE
        } else {
            4096
        };

        let sf_id = sf_cap.object_ref;
        let (gmem_handle, gpa) = {
            let sf = self
                .sharedframe_object(sf_id)
                .ok_or(VmmError::CapSpace("shared-frame object not found"))?;
            if page_index >= sf.len_pages() as u64 {
                return Err(VmmError::InvalidArgument(
                    "shared-frame page index outside the window",
                ));
            }
            // A-D1-2: a huge leaf installs 512 pages in one PDE -- the
            // whole extent must stay inside the delegated window, so
            // the window's authority never covers a gpa the leaf
            // would translate. A-D1-5: same rule at 1 GiB / 262144
            // pages for the PDPT-PS leaf.
            if (huge || gigantic) && page_index + leaf_pages > sf.len_pages() as u64 {
                return Err(VmmError::InvalidArgument(if gigantic {
                    "shared-frame 1 GiB extent outside the window"
                } else {
                    "shared-frame huge extent outside the window"
                }));
            }
            (sf.gmem_handle(), sf.gpa_base() + page_index * 4096)
        };
        // A-D1-8: the window's effective rights bound at this page is
        // the chain minimum -- its own narrowed entries plus every
        // live ancestor's. An install whose flags escape the bound
        // would silently re-widen what an ancestor's protect demoted,
        // so the door refuses before any record commits -- the same
        // demote-only discipline the protect door enforces on its
        // installs. The door-scoped leaf-size bits stay outside the
        // rights alphabet the bound watches. F-W5RN-REV-1: a leaf-class
        // install consults at covering-leaf granularity -- every page
        // the leaf would translate is bound-checked, so a bound
        // recorded at an interior page of the extent cannot be
        // re-widened by an unmap+remap at the covering base.
        let rights_bound = self.sharedframe_effective_bound(sf_id, gpa, leaf_pages);
        if (map_flags & crate::syscall::FRAME_MAP_KNOWN_BITS) & !rights_bound != 0 {
            return Err(VmmError::InvalidMapping(
                "shared-frame install exceeds the window's narrowed rights bound",
            ));
        }
        if (huge || gigantic) && gpa % leaf_size != 0 {
            return Err(VmmError::InvalidArgument(if gigantic {
                "shared-frame 1 GiB install requires a 1 GiB-aligned window position"
            } else {
                "shared-frame huge install requires a 2 MiB-aligned window position"
            }));
        }
        if (huge || gigantic) && user_vaddr % leaf_size != 0 {
            return Err(VmmError::InvalidArgument(if gigantic {
                "shared-frame 1 GiB install requires a 1 GiB-aligned virtual address"
            } else {
                "shared-frame huge install requires a 2 MiB-aligned virtual address"
            }));
        }

        // The bound gmem must still be the exact instance the window was
        // minted against -- a dead/recycled gmem ends the window's
        // authority (ADR-0002: revocation-of-source ends future use).
        if !self.slot_matches_handle(CapType::GuestMemory, gmem_handle) {
            return Err(VmmError::GmemNotFound);
        }
        // A-D1-7: resolution is class-blind -- the committed interval
        // covering the gpa wins whatever its memory type, and `uc`
        // carries that type through to the leaf's cache attribute.
        let (hpa, uc) = {
            let gmem = self.gmem_object(gmem_handle.id).ok_or(VmmError::GmemNotFound)?;
            let resolve = |gpa: u64| -> Option<(u64, bool)> {
                for iv in gmem.mappings.iter() {
                    if iv.covers_gpa(gpa) {
                        return Some((iv.hpa_base + (gpa - iv.gpa_base), iv.uc));
                    }
                }
                None
            };
            let Some((first, first_uc)) = resolve(gpa) else {
                return Err(VmmError::InvalidMapping(
                    "window page is not backed by committed coverage",
                ));
            };
            if huge || gigantic {
                // A-D1-2: every page of the 512-page extent must
                // resolve contiguously -- one huge PDE translates the
                // whole span, so a gap or a non-contiguous run refuses
                // the install outright rather than leave part of the
                // leaf unbacked. A-D1-5: the same re-resolution at
                // 262144 pages -- one PDPT-PS leaf translates its whole
                // span. A-D1-7: one leaf also carries ONE cache
                // attribute -- the run must be uniformly RAM or
                // uniformly UC; a class seam mid-extent refuses.
                for i in 1..leaf_pages {
                    match resolve(gpa + i * 4096) {
                        Some((h, u)) if h == first + i * 4096 && u == first_uc => {}
                        _ => {
                            return Err(VmmError::InvalidMapping(
                                "window extent is not contiguously backed by committed coverage",
                            ));
                        }
                    }
                }
            }
            (first, first_uc)
        };

        // The HPA must be the phys_base of a live frame-registry
        // object -- every committed guest-RAM page comes from a Frame
        // cap and every committed UC page from a claim-minted IoMem
        // object, both in `self.frames`, so the existing
        // base+size_bits identity carries A-D1-5/A-D1-7 unchanged: the
        // backing object's own granularity is the install granule -- a
        // 4 KiB request resolving INTO a coarser chunk (or a
        // huge/gigantic request onto a 4 KiB one) still refuses.
        // Frame-aligned bases keep both bookkeeping records under the
        // existing teardown consults (the frame-death sweep compares
        // translate() to `frame.phys_base`). A mid-extent hit on
        // either granularity still refuses.
        let wanted_size_bits = if gigantic {
            crate::syscall::FRAME_OBJECT_SIZE_BITS_1G
        } else if huge {
            crate::syscall::FRAME_OBJECT_SIZE_BITS_2M
        } else {
            crate::syscall::FRAME_OBJECT_SIZE_BITS_4K
        };
        let frame_handle = self
            .frames
            .iter()
            .enumerate()
            .find(|(_, slot)| {
                slot.object.as_ref().is_some_and(|f| {
                    f.phys_base().as_u64() == hpa && f.size_bits() == wanted_size_bits
                })
            })
            .map(|(i, slot)| ObjectHandle {
                id: (i + 1) as u64,
                generation: slot.generation,
            });
        let Some(frame_handle) = frame_handle else {
            return Err(VmmError::InvalidMapping(if gigantic {
                "window extent is not backed by a live 1 GiB frame"
            } else if huge {
                "window extent is not backed by a live 2 MiB frame"
            } else {
                "window page is not backed by a live 4 KiB frame"
            }));
        };
        if !crate::mm::vmm::vspace_is_registered(target_vspace) {
            return Err(VmmError::CapSpace("target VSpace is not registered"));
        }
        {
            let frame = self
                .frame_object(frame_handle.id)
                .ok_or(VmmError::CapSpace("backing frame object not found"))?;
            if frame
                .mappings()
                .iter()
                .flatten()
                .any(|m| m.vspace_root == target_vspace && m.user_vaddr == user_vaddr)
            {
                return Err(VmmError::InvalidMapping(
                    "frame already mapped at target virtual address",
                ));
            }
            // F-20-5: both record capacities are checked BEFORE the PTE
            // commits -- a PTE without its records is untraceable.
            if !frame.has_mapping_capacity() {
                return Err(VmmError::InvalidMapping(
                    "frame mapping record capacity reached",
                ));
            }
        }
        if !self
            .sharedframe_object(sf_id)
            .is_some_and(|sf| sf.has_install_capacity())
        {
            return Err(VmmError::InvalidMapping(
                "shared-frame install record capacity reached",
            ));
        }

        // A-D1-3: a window bound into a DMA domain must be able to
        // commit the paired domain-side record -- every refusal shape
        // lands pre-commit, never post (the F-20-5 discipline extended
        // to the domain ledger). The iova is the installed page's GPA
        // -- a bound window makes its guest-RAM installs DMA-visible at
        // the address the guest already programs.
        let (bound_domain, bound_bind_perms, dma_programmed) = self
            .sharedframe_object(sf_id)
            .map(|sf| {
                (
                    sf.dma_binding(),
                    sf.dma_bind_perms(),
                    sf.has_dma_program(),
                )
            })
            .unwrap_or((None, 0, false));
        if let Some(domain_handle) = bound_domain {
            // A-D1-7's claim-ledger design covers guest-RAM installs
            // only -- a UC install on a bound window would plant the
            // domain-side row against device memory with no designed
            // semantics, so it refuses before any record commits.
            if uc {
                return Err(VmmError::InvalidMapping(
                    "uc install on a dma-bound window",
                ));
            }
            if !self.slot_matches_handle(CapType::DmaDomain, domain_handle) {
                return Err(VmmError::InvalidMapping(
                    "bound dma domain is dead or recycled",
                ));
            }
            let domain = self
                .dma_domain_object(domain_handle.id)
                .ok_or(VmmError::CapSpace("bound DmaDomain object missing"))?;
            if !matches!(
                domain.lifecycle,
                crate::dma_domain::DmaDomainLifecycle::Created
                    | crate::dma_domain::DmaDomainLifecycle::Active
            ) {
                return Err(VmmError::InvalidMapping(
                    "bound dma domain is not in a mappable lifecycle",
                ));
            }
            // F-IOMMU-1-3 verbatim: a DID-stamped domain's claim-ledger
            // view diverges from hardware SLPTs -- no installs may
            // touch it. A-D1-8: `SYS_SHAREDFRAME_DMA_PROGRAM` already
            // armed the stamp's hardware domain with this window's SLPT
            // rows -- the refusal lifts only on the programmed window,
            // where every install plants its claim record AND its SLPT
            // twin.
            if domain.iommu_domain.is_some() && !dma_programmed {
                return Err(VmmError::InvalidMapping(
                    "bound dma domain is iommu-bound",
                ));
            }
            if domain.mappings.is_full() {
                return Err(VmmError::InvalidMapping(
                    "bound dma domain mapping table full",
                ));
            }
            if domain
                .mappings
                .iter()
                .any(|m| m.iova < gpa + leaf_size && gpa < m.iova + m.len)
            {
                return Err(VmmError::InvalidMapping(
                    "bound dma domain iova overlap",
                ));
            }
            // A-D1-10: the bound ceiling is decided inside the bound
            // consult -- an install it empties refuses before the PTE
            // commits, with the rest of the bound refusals.
            let mut eff_perms = crate::dma_domain::DMA_PERM_READ;
            if (map_flags & crate::syscall::FRAME_MAP_WRITE) != 0 {
                eff_perms |= crate::dma_domain::DMA_PERM_WRITE;
            }
            if bound_bind_perms != 0 {
                eff_perms &= bound_bind_perms;
            }
            if eff_perms == 0 {
                return Err(VmmError::InvalidMapping(
                    "bound install narrowed to empty domain visibility",
                ));
            }
        }

        let mut vmm = crate::mm::vmm::PageTableManager::new_for_process(target_vspace);
        if vmm
            .translate(crate::mm::address::VirtAddr::new(user_vaddr))
            .is_some()
        {
            return Err(VmmError::InvalidMapping(
                "virtual address already mapped",
            ));
        }
        let mut pte_flags = crate::mm::vmm::PageFlags::PRESENT
            | crate::mm::vmm::PageFlags::USER
            | crate::mm::vmm::PageFlags::NO_EXECUTE;
        if (map_flags & crate::syscall::FRAME_MAP_WRITE) != 0 {
            pte_flags = pte_flags | crate::mm::vmm::PageFlags::WRITABLE;
        }
        // A-D1-7: a UC-resolved install takes the interval's memory
        // type -- uncacheable by default (PWT|PCD, host PAT index 3),
        // write-combining when `FRAME_MAP_WC` is armed -- the
        // `SYS_VSPACE_MAP_FRAME` non-RAM leg verbatim, and a
        // RAM-backed install ignores WC exactly like the sibling door
        // does. On a PS leaf the WC attribute is `PAT_LARGE`: bit 7
        // on a PS leaf is the PS bit itself, not PAT.
        if uc {
            pte_flags = if (map_flags & crate::syscall::FRAME_MAP_WC) != 0 {
                pte_flags
                    | if huge || gigantic {
                        crate::mm::vmm::PageFlags::PAT_LARGE
                    } else {
                        crate::mm::vmm::PageFlags::PAT
                    }
            } else {
                pte_flags
                    | crate::mm::vmm::PageFlags::NO_CACHE
                    | crate::mm::vmm::PageFlags::WRITE_THROUGH
            };
        }
        if gigantic {
            // A-D1-5: one PDPT leaf -- same shootdown + rollback
            // contract as `map_huge_page`; a present PDPTE (a PD
            // holding any translation inside the span, or a prior
            // gigantic leaf) refuses inside the VMM before any
            // record commits.
            vmm.map_gigantic_page(
                crate::mm::address::VirtAddr::new(user_vaddr),
                PhysAddr::new(hpa),
                pte_flags,
            )
            .map_err(|_| VmmError::InvalidMapping("gigantic page table install failed"))?;
        } else if huge {
            // A-D1-2: one PD leaf -- same shootdown + rollback contract
            // as `map_page`; a present PDE (interior 4 KiB page or a
            // prior huge leaf) refuses inside the VMM before any
            // record commits.
            vmm.map_huge_page(
                crate::mm::address::VirtAddr::new(user_vaddr),
                PhysAddr::new(hpa),
                pte_flags,
            )
            .map_err(|_| VmmError::InvalidMapping("huge page table install failed"))?;
        } else {
            vmm.map_page(
                crate::mm::address::VirtAddr::new(user_vaddr),
                PhysAddr::new(hpa),
                pte_flags,
            )
            .map_err(|_| VmmError::InvalidMapping("page table allocation failed"))?;
        }

        let vspace_generation = crate::mm::vmm::vspace_generation_of(target_vspace);
        // A committed PTE without the frame record is the fail-closed
        // hazard -- the pre-checks above make both inserts infallible;
        // on the defensive Err arm the PTE is torn down in place.
        if self
            .frame_object_mut(frame_handle.id)
            .ok_or(VmmError::CapSpace("backing frame object vanished"))
            .and_then(|frame| {
                frame
                    .add_mapping(target_vspace, user_vaddr, map_flags, root_cnode)
                    .map_err(|_| VmmError::InvalidMapping("frame mapping record capacity reached"))
            })
            .is_err()
        {
            // F-VS-2: on a wedged shootdown re-drive once and mark any
            // record pending -- the frame is never silently freed
            // unproven-remote.
            let unmap_unproven = matches!(
                vmm.unmap_page(crate::mm::address::VirtAddr::new(user_vaddr)),
                Err(crate::mm::vmm::UnmapError::ShootdownFailed(..))
            ) && crate::mm::vmm::PageTableManager::retry_vspace_shootdown(
                target_vspace,
                crate::mm::address::VirtAddr::new(user_vaddr),
            )
            .is_err();
            if unmap_unproven {
                if let Some(frame) = self.frame_object_mut(frame_handle.id) {
                    frame.mark_mapping_pending(target_vspace, user_vaddr);
                }
            }
            return Err(VmmError::InvalidMapping(
                "frame mapping record capacity reached",
            ));
        }
        // A-D1-3: a bound window's install plants the domain-side
        // `DmaMapping` (iova = installed GPA, len = `leaf_size` --
        // the leaf's DMA-visible span, perms = the install's
        // effective rights -- READ always, WRITE only when
        // `FRAME_MAP_WRITE` armed the PTE) plus its `dma_ref_count`
        // inside the same hold -- the window's sweeps release it from
        // `drop_shared_install_records`, and the domain's own free
        // sweeps it from its side, after which the stale install
        // record matches nothing and drops clean. The planted row
        // never exceeds the authority the installer presented
        // (`perms ⊆ cap rights` discipline transposed from
        // `dma_domain_map`).
        let dma_install = if let Some(domain_handle) = bound_domain {
            let mut perms = crate::dma_domain::DMA_PERM_READ;
            if (map_flags & crate::syscall::FRAME_MAP_WRITE) != 0 {
                perms |= crate::dma_domain::DMA_PERM_WRITE;
            }
            // A-D1-10: the bound perms ceiling narrows the row -- pure
            // narrowing (`&`), never a widening (the empty case already
            // refused in the bound consult above).
            if bound_bind_perms != 0 {
                perms &= bound_bind_perms;
            }
            let mapping = crate::dma_domain::DmaMapping {
                iova: gpa,
                frame_ref: frame_handle.id,
                len: leaf_size,
                perms,
            };
            // A-D1-8: a dma-programmed window's install also plants the
            // hardware SLPT row -- iova = installed GPA -> the backing
            // frame's phys base at the install's effective perms.
            // A-D1-11: the row is domain-shared -- it plants through the
            // first still-assigned member of the recorded device-set.
            // `map_domain_iova` re-checks the bdf's live assignment
            // inside the manager hold (the m-35-2 stale-stamp guard):
            // a detached member refuses `PermissionDenied` and the next
            // member is tried; every recorded member failing means no
            // live member exists -- fail closed. A refused SLPT plant
            // unwinds the committed PTE and frame record -- the claim
            // row is never planted without its hardware twin.
            #[cfg(all(feature = "iommu-program", not(test)))]
            if dma_programmed {
                let slpt_ok = self
                    .dma_domain_object(domain_handle.id)
                    .and_then(|d| d.iommu_domain)
                    .map(crate::iommu::DmaDomainId)
                    .map(|did| {
                        for member in self
                            .sharedframe_object(sf_id)
                            .map(|sf| sf.dma_programmed_devices())
                            .unwrap_or([None; MAX_DMA_PROGRAMMED_DEVICES])
                            .iter()
                            .flatten()
                        {
                            match crate::iommu::map_domain_iova(
                                unpack_dma_device_bdf(*member),
                                did,
                                crate::iommu::Iova(gpa),
                                crate::iommu::Hpa(hpa),
                                leaf_size,
                                crate::iommu::DmaPerms {
                                    read: true,
                                    write: (perms & crate::dma_domain::DMA_PERM_WRITE) != 0,
                                },
                            ) {
                                Ok(()) => return true,
                                Err(crate::iommu::IommuError::PermissionDenied) => continue,
                                Err(_) => break,
                            }
                        }
                        // A half-planted range is drained -- a real
                        // drain failure is named, never discarded
                        // (F-SD-2, corr-w25-space-doors): the refuse
                        // below returns Err either way, so the residue
                        // print is the disclosure channel for a zombie
                        // row (the F-DMA-4 error classification
                        // verbatim; the claim row never commits on this
                        // arm, so there is no ledger row to keep
                        // drain-pending).
                        match crate::iommu::unmap_domain_iova(
                            did,
                            crate::iommu::Iova(gpa),
                            leaf_size,
                        ) {
                            Ok(_)
                            | Err(crate::iommu::IommuError::UnsupportedMapping)
                            | Err(crate::iommu::IommuError::DomainNotFound) => {}
                            Err(err) => {
                                crate::serial_println!(
                                    "[CAP] sharedframe_map slpt drain residue: {err:?} at iova={gpa:#x}"
                                );
                            }
                        }
                        false
                    })
                    .unwrap_or(false);
                if !slpt_ok {
                    // F-VS-2: unproven-remote frame -- re-drive once; a
                    // still-wedged remote keeps the record pending so
                    // the next sweep re-drives it.
                    let unmap_unproven = matches!(
                        vmm.unmap_page(crate::mm::address::VirtAddr::new(user_vaddr)),
                        Err(crate::mm::vmm::UnmapError::ShootdownFailed(..))
                    ) && crate::mm::vmm::PageTableManager::retry_vspace_shootdown(
                        target_vspace,
                        crate::mm::address::VirtAddr::new(user_vaddr),
                    )
                    .is_err();
                    if let Some(frame) = self.frame_object_mut(frame_handle.id) {
                        if unmap_unproven {
                            frame.mark_mapping_pending(target_vspace, user_vaddr);
                        } else {
                            frame.remove_mapping_exact(FrameMapping {
                                vspace_root: target_vspace,
                                vspace_generation,
                                user_vaddr,
                                map_flags,
                                mapper_cspace_root: root_cnode,
                                shootdown_pending: false,
                            });
                        }
                    }
                    return Err(VmmError::InvalidMapping(
                        "bound dma domain slpt install refused",
                    ));
                }
            }
            // w9-iommu-nested-shadow: on coverage carrying a first-level
            // arm the install's shadowed FL row plants in the same
            // commit -- `gva = user_vaddr` (the first-level input the
            // bound window's translation presents), `gpa`/len/perms the
            // claim tuple the SLPT twin took. The device-set member
            // loop discriminates the guard verbatim: `PermissionDenied`
            // tries the next member, every member failing is a failed
            // plant. A refused plant unwinds exactly like the SL
            // refusal -- both twins drain best-effort, the PTE + frame
            // record retire, the door refuses. Runs under cfg(test)
            // too: the ledger is pure record, the real machinery
            // mirrors production byte-for-byte.
            #[cfg(any(feature = "iommu-program", test))]
            if dma_programmed {
                let fl_ok = self
                    .dma_domain_object(domain_handle.id)
                    .and_then(|d| d.iommu_domain)
                    .map(crate::iommu::DmaDomainId)
                    .map(|did| {
                        if !crate::iommu::domain_fl_capable(did) {
                            // No first-level arm on this coverage --
                            // nothing to plant; second-level-only path.
                            return true;
                        }
                        for member in self
                            .sharedframe_object(sf_id)
                            .map(|sf| sf.dma_programmed_devices())
                            .unwrap_or([None; MAX_DMA_PROGRAMMED_DEVICES])
                            .iter()
                            .flatten()
                        {
                            match crate::iommu::map_domain_fl(
                                unpack_dma_device_bdf(*member),
                                did,
                                crate::iommu::Gva(user_vaddr),
                                crate::iommu::Gpa(gpa),
                                leaf_size,
                                crate::iommu::DmaPerms {
                                    read: true,
                                    write: (perms & crate::dma_domain::DMA_PERM_WRITE) != 0,
                                },
                            ) {
                                Ok(()) => return true,
                                Err(crate::iommu::IommuError::PermissionDenied) => continue,
                                Err(_) => break,
                            }
                        }
                        // A half-planted pair is drained -- both twins,
                        // each result classified and named (F-SD-2,
                        // corr-w25-space-doors): a live row beside a
                        // refused claim prints residue rather than
                        // absorbing the failure.
                        match crate::iommu::unmap_domain_fl(
                            did,
                            crate::iommu::Gpa(gpa),
                            leaf_size,
                        ) {
                            Ok(_)
                            | Err(crate::iommu::IommuError::UnsupportedMapping)
                            | Err(crate::iommu::IommuError::DomainNotFound) => {}
                            Err(err) => {
                                crate::serial_println!(
                                    "[CAP] sharedframe_map fl drain residue: {err:?} at gpa={gpa:#x}"
                                );
                            }
                        }
                        match crate::iommu::unmap_domain_iova(
                            did,
                            crate::iommu::Iova(gpa),
                            leaf_size,
                        ) {
                            Ok(_)
                            | Err(crate::iommu::IommuError::UnsupportedMapping)
                            | Err(crate::iommu::IommuError::DomainNotFound) => {}
                            Err(err) => {
                                crate::serial_println!(
                                    "[CAP] sharedframe_map slpt drain residue: {err:?} at iova={gpa:#x}"
                                );
                            }
                        }
                        false
                    })
                    .unwrap_or(false);
                if !fl_ok {
                    let unmap_unproven = matches!(
                        vmm.unmap_page(crate::mm::address::VirtAddr::new(user_vaddr)),
                        Err(crate::mm::vmm::UnmapError::ShootdownFailed(..))
                    ) && crate::mm::vmm::PageTableManager::retry_vspace_shootdown(
                        target_vspace,
                        crate::mm::address::VirtAddr::new(user_vaddr),
                    )
                    .is_err();
                    if let Some(frame) = self.frame_object_mut(frame_handle.id) {
                        if unmap_unproven {
                            frame.mark_mapping_pending(target_vspace, user_vaddr);
                        } else {
                            frame.remove_mapping_exact(FrameMapping {
                                vspace_root: target_vspace,
                                vspace_generation,
                                user_vaddr,
                                map_flags,
                                mapper_cspace_root: root_cnode,
                                shootdown_pending: false,
                            });
                        }
                    }
                    return Err(VmmError::InvalidMapping(
                        "bound dma domain fl install refused",
                    ));
                }
            }
            let mut claim_binding = None;
            let planted = self
                .dma_domain_object_mut(domain_handle.id)
                .map(|domain| {
                    if domain.mappings.push(mapping).is_err() {
                        return false;
                    }
                    // The first committed claim row is a real map:
                    // the lifecycle advances `Created → Active` and
                    // the domain's `claim_binding` discharges its
                    // `Bound → Active` edge -- the same commit edges
                    // `dma_domain_map` fires.
                    if domain.lifecycle == crate::dma_domain::DmaDomainLifecycle::Created {
                        domain.lifecycle = crate::dma_domain::DmaDomainLifecycle::Active;
                    }
                    claim_binding = domain.claim_binding;
                    true
                })
                .unwrap_or(false);
            if !planted {
                let unmap_unproven = matches!(
                    vmm.unmap_page(crate::mm::address::VirtAddr::new(user_vaddr)),
                    Err(crate::mm::vmm::UnmapError::ShootdownFailed(..))
                ) && crate::mm::vmm::PageTableManager::retry_vspace_shootdown(
                    target_vspace,
                    crate::mm::address::VirtAddr::new(user_vaddr),
                )
                .is_err();
                if let Some(frame) = self.frame_object_mut(frame_handle.id) {
                    if unmap_unproven {
                        frame.mark_mapping_pending(target_vspace, user_vaddr);
                    } else {
                        frame.remove_mapping_exact(FrameMapping {
                            vspace_root: target_vspace,
                            vspace_generation,
                            user_vaddr,
                            map_flags,
                            mapper_cspace_root: root_cnode,
                            shootdown_pending: false,
                        });
                    }
                }
                // A-D1-8: an SLPT row whose claim twin could not commit
                // is drained -- nothing stays mapped unrecorded.
                #[cfg(all(feature = "iommu-program", not(test)))]
                if dma_programmed {
                    if let Some(did) = self
                        .dma_domain_object(domain_handle.id)
                        .and_then(|d| d.iommu_domain)
                    {
                        // F-SD-2 (corr-w25-space-doors): the drain
                        // result is classified and named -- a failed
                        // drain leaves a live row the ledger never
                        // recorded, which must print, not absorb.
                        match crate::iommu::unmap_domain_iova(
                            crate::iommu::DmaDomainId(did),
                            crate::iommu::Iova(gpa),
                            leaf_size,
                        ) {
                            Ok(_)
                            | Err(crate::iommu::IommuError::UnsupportedMapping)
                            | Err(crate::iommu::IommuError::DomainNotFound) => {}
                            Err(err) => {
                                crate::serial_println!(
                                    "[CAP] sharedframe_map slpt drain residue: {err:?} at iova={gpa:#x}"
                                );
                            }
                        }
                    }
                }
                // w9-iommu-nested-shadow: the FL twin drains on the same
                // claim-fail -- drain-by-record, capability never
                // consulted.
                #[cfg(any(feature = "iommu-program", test))]
                if dma_programmed {
                    if let Some(did) = self
                        .dma_domain_object(domain_handle.id)
                        .and_then(|d| d.iommu_domain)
                    {
                        match crate::iommu::unmap_domain_fl(
                            crate::iommu::DmaDomainId(did),
                            crate::iommu::Gpa(gpa),
                            leaf_size,
                        ) {
                            Ok(_)
                            | Err(crate::iommu::IommuError::UnsupportedMapping)
                            | Err(crate::iommu::IommuError::DomainNotFound) => {}
                            Err(err) => {
                                crate::serial_println!(
                                    "[CAP] sharedframe_map fl drain residue: {err:?} at gpa={gpa:#x}"
                                );
                            }
                        }
                    }
                }
                return Err(VmmError::InvalidMapping(
                    "bound dma domain mapping table full",
                ));
            }
            if let Some(frame) = self.frame_object_mut(frame_handle.id) {
                // F-CS-3: saturate parity -- never wraps to 0 in one
                // step; past-MAX increments are dropped (under-count),
                // so the count unwinds to 0 early -- fail-open.
                frame.dma_ref_count = frame.dma_ref_count.saturating_add(1);
            } else {
                // F-PC-4 (fix-w25-pmm-cdt): an install that commits
                // with its retention skipped is named, never silent.
                crate::serial_println!(
                    "[CAP] shared dma install: frame {} missing -- retention skipped",
                    frame_handle.id
                );
            }
            // Mark after the claim row commits -- a failed plant is not
            // delivered-cap use.
            if let Some((device, claim_gen)) = claim_binding {
                let _ = ownership::mark_claim_active(&device, claim_gen);
            }
            Some(SharedDmaInstall {
                domain: domain_handle,
                mapping,
            })
        } else {
            None
        };
        let install = SharedInstall {
            frame: frame_handle,
            gpa,
            vspace_root: target_vspace,
            vspace_generation,
            user_vaddr,
            map_flags,
            mapper_cspace_root: root_cnode,
            dma: dma_install,
            uc,
            leaf_pages: leaf_pages as u32,
        };
        let sf = self
            .sharedframe_object_mut(sf_id)
            .ok_or(VmmError::CapSpace("shared-frame object vanished"))?;
        if sf.add_install(install).is_err() {
            // Unreachable after the pre-check under this hold -- unwind
            // every committed record rather than leave a trace-less
            // PTE or an orphan domain row.
            // F-VS-2: on a wedged shootdown re-drive once, then keep the
            // record pending -- see the F-VS-2 arms above.
            let unmap_unproven = matches!(
                vmm.unmap_page(crate::mm::address::VirtAddr::new(user_vaddr)),
                Err(crate::mm::vmm::UnmapError::ShootdownFailed(..))
            ) && crate::mm::vmm::PageTableManager::retry_vspace_shootdown(
                target_vspace,
                crate::mm::address::VirtAddr::new(user_vaddr),
            )
            .is_err();
            if let Some(dma) = install.dma {
                self.drop_shared_dma_record(dma);
            }
            if unmap_unproven {
                if let Some(frame) = self.frame_object_mut(frame_handle.id) {
                    frame.mark_mapping_pending(target_vspace, user_vaddr);
                }
            } else if let Some(frame) = self.frame_object_mut(frame_handle.id) {
                frame.remove_mapping_exact(FrameMapping {
                    vspace_root: target_vspace,
                    vspace_generation,
                    user_vaddr,
                    map_flags,
                    mapper_cspace_root: root_cnode,
                    shootdown_pending: false,
                });
            }
            return Err(VmmError::InvalidMapping(
                "shared-frame install record capacity reached",
            ));
        }
        Ok(hpa)
    }

    /// A-D1-1 `SYS_SHAREDFRAME_UNMAP` -- batch-uninstall the window's
    /// user-space translations. Owner discipline (ADR-0002): the
    /// `owner_cspace_root` caller with `WRITE` sweeps every install; a
    /// non-owner with `REVOKE` sweeps only the installs its own root
    /// recorded as `mapper_cspace_root`. Each removal follows the
    /// `unmap_frame_translations` consult: a Destroyed owner is stale
    /// bookkeeping (records drop), a NeverRegistered one fails closed,
    /// a shootdown failure marks the frame record pending and refuses --
    /// committed removals persist and the door is idempotent. Returns
    /// the number of installs removed.
    pub(crate) fn sharedframe_unmap(
        &mut self,
        root_cnode: ObjectHandle,
        sf_cptr: u64,
    ) -> Result<u64, VmmError> {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(VmmError::CapSpace("CSpace root is dead or recycled"));
        }
        let sf_cap = self
            .lookup_slot_cap(root_cnode.id, sf_cptr)
            .ok_or(VmmError::InvalidArgument("shared-frame cap not found"))?;
        if sf_cap.cap_type != CapType::SharedFrame {
            return Err(VmmError::CapSpace("capability is not a SharedFrame"));
        }
        Self::require_valid_cdt(&sf_cap)?;
        if !self.cap_names_live_object(&sf_cap) {
            return Err(VmmError::CapSpace("shared-frame cap is stale"));
        }
        let sf_id = sf_cap.object_ref;
        let owner = self
            .sharedframe_object(sf_id)
            .map(|sf| sf.owner_cspace_root())
            .ok_or(VmmError::CapSpace("shared-frame object not found"))?;
        let mapper_filter = if owner == root_cnode {
            if !sf_cap.has_right(CapRights::WRITE) {
                return Err(VmmError::CapSpace(
                    "shared-frame owner unmap requires WRITE on the cap",
                ));
            }
            None
        } else {
            if !sf_cap.has_right(CapRights::REVOKE) {
                return Err(VmmError::CapSpace(
                    "shared-frame unmap across CSpace roots requires REVOKE",
                ));
            }
            Some(root_cnode)
        };
        match self.sweep_shared_installs(sf_id, mapper_filter) {
            Ok(removed) => Ok(removed as u64),
            Err(()) => Err(VmmError::InvalidMapping(
                "an installed translation could not be removed",
            )),
        }
    }

    /// A-D1-3 `SYS_SHAREDFRAME_DMA_BIND` -- row 79: bind the window
    /// into a DMA domain so that later `SYS_SHAREDFRAME_MAP` installs
    /// plant domain-side `DmaMapping` records (iova = installed GPA,
    /// perms = the install's effective rights) and the window's pages
    /// become DMA-visible under the
    /// domain's iommu context. `RDI` = shared-frame CPtr (`WRITE`),
    /// `RSI` = `DmaDomain` CPtr (`WRITE` -- every domain-mutating door
    /// gates `WRITE`; `GRANT` alone never authorizes a domain
    /// mutation, A16-D-5). The binding is sticky on the object -- once
    /// recorded it is generation-checked at every consult and never
    /// cleared (`bind_iommu_did`'s discipline): a same-domain re-bind
    /// is idempotent, a re-bind against a *different live* domain
    /// refuses, and only a dead/recycled domain makes the record
    /// stale enough to re-bind. A window with live installs refuses --
    /// bind precedes installation, so domain-table capacity and
    /// overlap stay honest at map time (no retroactive planting).
    /// The window's unmap/destroy cascades release each install's
    /// domain row (`drop_shared_dma_record`); the domain's own
    /// teardown is symmetric from its side and leaves the window's
    /// record stale-but-safe.
    pub(crate) fn sharedframe_dma_bind(
        &mut self,
        root_cnode: ObjectHandle,
        shared_cptr: u64,
        domain_cptr: u64,
        bind_perms: u64,
    ) -> Result<(), VmmError> {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(VmmError::CapSpace("CSpace root is dead or recycled"));
        }
        let root_cnode_id = root_cnode.id;
        let sf_cap = self
            .lookup_slot_cap(root_cnode_id, shared_cptr)
            .ok_or(VmmError::CapSpace("shared-frame cap not found"))?;
        if sf_cap.cap_type != CapType::SharedFrame || !sf_cap.has_right(CapRights::WRITE) {
            return Err(VmmError::CapSpace(
                "shared-frame dma bind requires WRITE on the cap",
            ));
        }
        Self::require_valid_cdt(&sf_cap)?;
        if !self.cap_names_live_object(&sf_cap) {
            return Err(VmmError::CapSpace(
                "shared-frame cap names a dead object",
            ));
        }
        let domain_cap = self
            .lookup_slot_cap(root_cnode_id, domain_cptr)
            .ok_or(VmmError::CapSpace("dma domain cap not found"))?;
        if domain_cap.cap_type != CapType::DmaDomain || !domain_cap.has_right(CapRights::WRITE) {
            return Err(VmmError::CapSpace(
                "dma bind requires a DmaDomain cap with WRITE",
            ));
        }
        Self::require_valid_cdt(&domain_cap)?;
        if !self.cap_names_live_object(&domain_cap) {
            return Err(VmmError::CapSpace(
                "dma domain cap names a dead object",
            ));
        }
        // A-D1-10: the RDX word is a rights mask over
        // `DMA_PERM_READ | DMA_PERM_WRITE` -- bits outside the mask are
        // malformed input, refused before any state consult (0 = the
        // pre-amendment unrestricted default).
        if (bind_perms
            & !((crate::dma_domain::DMA_PERM_READ | crate::dma_domain::DMA_PERM_WRITE) as u64))
            != 0
        {
            return Err(VmmError::InvalidArgument(
                "unknown dma bind perms",
            ));
        }
        let domain_handle = ObjectHandle {
            id: domain_cap.object_ref,
            generation: domain_cap.object_gen,
        };
        let sf_id = sf_cap.object_ref;
        let existing = self
            .sharedframe_object(sf_id)
            .and_then(|sf| sf.dma_binding());
        if let Some(existing) = existing {
            if existing == domain_handle {
                // A-D1-10: re-bind on the same live domain -- effective
                // masks compare with 0 ≡ R|W, so an identical re-bind
                // stays idempotent; a strict-subset word re-stamps the
                // ceiling (narrowing only); widening or disjoint words
                // refuse.
                let current = match self
                    .sharedframe_object(sf_id)
                    .map(|sf| sf.dma_bind_perms())
                    .unwrap_or(0)
                {
                    0 => crate::dma_domain::DMA_PERM_READ | crate::dma_domain::DMA_PERM_WRITE,
                    word => word,
                };
                let new = if bind_perms == 0 {
                    crate::dma_domain::DMA_PERM_READ | crate::dma_domain::DMA_PERM_WRITE
                } else {
                    bind_perms as u8
                };
                if new == current {
                    return Ok(());
                }
                if (new & !current) != 0 {
                    return Err(VmmError::InvalidMapping(
                        "shared-frame dma re-bind may only narrow bound perms",
                    ));
                }
                // Narrowing re-stamp -- falls through the installs-live
                // refusal and the lifecycle/iommu gates below like any
                // other bind.
            } else {
                if self.slot_matches_handle(CapType::DmaDomain, existing) {
                    return Err(VmmError::InvalidMapping(
                        "shared-frame already bound to a live dma domain",
                    ));
                }
                // The recorded domain is dead or recycled -- its own free
                // already swept its mappings and ref counts, so the stale
                // record may be overwritten by a fresh bind.
            }
        }
        if self
            .sharedframe_object(sf_id)
            .is_some_and(|sf| sf.installed().iter().any(|i| i.is_some()))
        {
            return Err(VmmError::InvalidMapping(
                "shared-frame has live installs -- bind precedes installation",
            ));
        }
        let domain = self
            .dma_domain_object(domain_handle.id)
            .ok_or(VmmError::CapSpace("DmaDomain object missing"))?;
        if !matches!(
            domain.lifecycle,
            crate::dma_domain::DmaDomainLifecycle::Created
                | crate::dma_domain::DmaDomainLifecycle::Active
        ) {
            return Err(VmmError::InvalidMapping(
                "dma domain is not in a mappable lifecycle",
            ));
        }
        // F-IOMMU-1-3 verbatim: binding to a DID-stamped domain is
        // refused -- its claim-ledger view diverges from hardware SLPTs.
        if domain.iommu_domain.is_some() {
            return Err(VmmError::InvalidMapping(
                "dma domain is iommu-bound",
            ));
        }
        self.sharedframe_object_mut(sf_id)
            .ok_or(VmmError::CapSpace("SharedFrame object missing"))?
            .bind_dma_domain(domain_handle, bind_perms as u8);
        Ok(())
    }

    /// A-D1-8 `SYS_SHAREDFRAME_DMA_PROGRAM` -- wire the claim-ledger
    /// binding down onto hardware (the A-D1-3 named out-of-scope item:
    /// "a follow-on slice wires the context-table programming door").
    /// `shared_cptr` must carry WRITE; `device_cptr` resolves the
    /// `SYS_DMA_ATTACH_DEVICE`@64 way -- VirtioDevice cap + READ →
    /// active entry → bdf. The window must be dma-bound, the bound
    /// domain must be DID-stamped (`SYS_DMA_ATTACH_DEVICE` is the only
    /// provenance of a hardware domain -- a never-attached domain has no
    /// second-level page table to program), and the named device must
    /// already carry that DID's assignment. The door then extends the
    /// domain's bound authority by the window's span (`[gpa_base,
    /// gpa_end)` at device R|W -- the ceiling every install's
    /// `perms ⊆ cap rights` row already fits inside), plants every
    /// LIVE install's `iova = gpa -> hpa` on the domain's second-level
    /// page table at the install's effective perms, and re-programs
    /// the device's context under the domain
    /// (`attach_and_program_device`'s same-domain re-point is the
    /// legal idempotent arm). A live install whose backing frame died
    /// is skipped -- there is no HPA to program. The window carries the
    /// programmed device from here on: later `SYS_SHAREDFRAME_MAP`
    /// installs on it plant each claim row's SLPT twin at commit, and
    /// the unmap/destroy cascades drain the twin with the record.
    /// `reserved` must be 0. Idempotent -- a re-run after a mid-door
    /// refusal re-adds the authority span and re-plants rows
    /// (`AlreadyMapped` reads as planted); SLPT rows planted before a
    /// mid-door refusal persist, so the door is re-runnable to
    /// completion. Returns the installs programmed.
    ///
    /// The error alphabet is the DMA family's (`DmaDomainError`
    /// `as_return_code`): `SYS_ERR_DMA_UNSUPPORTED` when the build
    /// carries no `iommu-program`/`virtio` program leg or the bound
    /// domain is unstamped; `SYS_ERR_DMA_DENIED` for the cap,
    /// lifecycle, binding, and assignment gates.
    pub(crate) fn sharedframe_dma_program(
        &mut self,
        root_cnode: ObjectHandle,
        shared_cptr: u64,
        device_cptr: u64,
        reserved: u64,
    ) -> Result<u64, DmaDomainError> {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(DmaDomainError::CapSpace("CSpace root is dead or recycled"));
        }
        let root_cnode_id = root_cnode.id;

        #[cfg(all(
            not(test),
            feature = "iommu-program",
            feature = "virtio",
            feature = "r02b-i1-logical-topology"
        ))]
        {
            if reserved != 0 {
                return Err(DmaDomainError::InvalidArgument(
                    "reserved arg must be zero",
                ));
            }
            let sf_cap = self
                .lookup_slot_cap(root_cnode_id, shared_cptr)
                .ok_or(DmaDomainError::CapSpace("shared-frame cap not found"))?;
            if sf_cap.cap_type != CapType::SharedFrame || !sf_cap.has_right(CapRights::WRITE) {
                return Err(DmaDomainError::CapSpace(
                    "shared-frame dma program requires WRITE on the cap",
                ));
            }
            if sf_cap.cdt_node == CDT_NODE_NONE
                || !CDT.lock().is_valid_at(sf_cap.cdt_node, sf_cap.cdt_gen)
            {
                return Err(DmaDomainError::CdtInvalid);
            }
            if !self.cap_names_live_object(&sf_cap) {
                return Err(DmaDomainError::CapSpace(
                    "shared-frame cap names a dead object",
                ));
            }
            let sf_id = sf_cap.object_ref;
            let domain_handle = self
                .sharedframe_object(sf_id)
                .and_then(|sf| sf.dma_binding())
                .ok_or(DmaDomainError::InvalidState(
                    "shared-frame window is not dma-bound",
                ))?;
            if !self.slot_matches_handle(CapType::DmaDomain, domain_handle) {
                return Err(DmaDomainError::InvalidState(
                    "bound dma domain is dead or recycled",
                ));
            }
            let domain = self
                .dma_domain_object(domain_handle.id)
                .ok_or(DmaDomainError::CapSpace("bound DmaDomain object missing"))?;
            if !matches!(
                domain.lifecycle,
                crate::dma_domain::DmaDomainLifecycle::Created
                    | crate::dma_domain::DmaDomainLifecycle::Active
            ) {
                return Err(DmaDomainError::InvalidState(
                    "bound dma domain is not in a mappable lifecycle",
                ));
            }
            // The stamped DID is the only hardware-domain provenance --
            // `SYS_DMA_ATTACH_DEVICE` mints it; a never-attached
            // domain has no second-level page table to program.
            let did = domain.iommu_domain.map(crate::iommu::DmaDomainId).ok_or(
                DmaDomainError::UnsupportedBackend(
                    "bound dma domain is not iommu-stamped -- attach precedes program",
                ),
            )?;
            let device_cap = self
                .lookup_slot_cap(root_cnode_id, device_cptr)
                .ok_or(DmaDomainError::CapSpace("no device cap at cptr"))?;
            if device_cap.cap_type != CapType::VirtioDevice {
                return Err(DmaDomainError::InvalidArgument(
                    "device cap is not a VirtioDevice",
                ));
            }
            // F-VIO-1 residue: a handle whose slot was freed and reused names a
            // different device -- refuse it (see `virtio_handle_names_live_entry`).
            if !virtio_handle_names_live_entry(&device_cap) {
                return Err(DmaDomainError::InvalidState(
                    "VirtioDevice handle is stale (slot reused)",
                ));
            }
            if !device_cap.has_right(CapRights::READ) {
                return Err(DmaDomainError::NoAuthority);
            }
            let bdf = {
                let Some(inner) =
                    crate::virtio::handoff::with_entry(device_cap.object_ref, |entry| {
                        if !entry.active {
                            return None;
                        }
                        Some(entry.bdf)
                    })
                else {
                    return Err(DmaDomainError::InvalidState(
                        "VirtioDevice entry not found",
                    ));
                };
                inner.ok_or(DmaDomainError::InvalidState(
                    "VirtioDevice entry is not active",
                ))?
            };
            // The named device is the anchor member -- it must already
            // carry the bound domain's DID (attach is the
            // assignment's only provenance; an unattached or
            // foreign-assigned device is not this window's context to
            // program). A-D1-11: the door then sweeps the whole bound
            // device-set -- every device carrying the bound DID's live
            // assignment -- not the anchor alone. The assignments
            // ledger is the set's only provenance, the same table the
            // anchor check consults.
            if crate::iommu::assignment_domain(bdf) != Some(did) {
                return Err(DmaDomainError::InvalidState(
                    "device is not attached to the window's bound dma domain",
                ));
            }
            let device_set = crate::iommu::assigned_devices(did);
            if device_set.is_empty() {
                // Unreachable in practice -- the anchor's live
                // assignment proves the set non-empty -- but an empty
                // set never mints a program proof.
                return Err(DmaDomainError::InvalidState(
                    "bound device-set is empty",
                ));
            }
            // Records-first: the window's program record is bounded --
            // a set that cannot be recorded refuses before any
            // context-table slot is touched.
            if device_set.len() > MAX_DMA_PROGRAMMED_DEVICES {
                return Err(DmaDomainError::InvalidState(
                    "bound device-set exceeds the program record bound",
                ));
            }
            // The delegated window is the authority's one approved
            // range -- the SharedFrame holder's WRITE is the delegation
            // proof; every bound install's `perms ⊆ cap rights` row
            // already fits inside.
            let (gpa_base, gpa_end) = self
                .sharedframe_object(sf_id)
                .map(|sf| (sf.gpa_base(), sf.gpa_end()))
                .ok_or(DmaDomainError::CapSpace("SharedFrame object missing"))?;
            crate::iommu::authorize_domain_iova_span(did, gpa_base, gpa_end - gpa_base)
                .map_err(map_iommu_error)?;
            // Every live install plants its SLPT row -- iova = the
            // installed GPA, hpa = the backing frame's phys base, len =
            // the leaf span, perms = the install's effective rights.
            // A stale install skips whether its backing slot is empty
            // or recycled -- the backing consult is generation-exact
            // (`frame_object_at`, the `slot_matches_handle` convention
            // every sibling sweep carries), so a retyped frame can
            // never mint an hpa grant under this install's iova;
            // `AlreadyMapped` is the idempotent re-program arm and
            // counts as planted.
            let mut programmed = 0u64;
            {
                let sf = self
                    .sharedframe_object(sf_id)
                    .ok_or(DmaDomainError::CapSpace("SharedFrame object missing"))?;
                for install in sf.installed().iter().flatten() {
                    let Some(frame) = self.frame_object_at(install.frame) else {
                        continue;
                    };
                    match crate::iommu::map_domain_iova(
                        bdf,
                        did,
                        crate::iommu::Iova(install.gpa),
                        crate::iommu::Hpa(frame.phys_base().as_u64()),
                        install.leaf_pages as u64 * 4096,
                        crate::iommu::DmaPerms {
                            read: true,
                            // A-D1-10: the twin mirrors the claim
                            // row's stamped word -- a bind ceiling
                            // narrows the hardware grant the same as
                            // the ledger (identical to the install's
                            // own rights when no ceiling applies).
                            write: install
                                .dma
                                .map(|d| {
                                    (d.mapping.perms & crate::dma_domain::DMA_PERM_WRITE) != 0
                                })
                                .unwrap_or_else(|| {
                                    (install.map_flags & crate::syscall::FRAME_MAP_WRITE) != 0
                                }),
                        },
                    ) {
                        Ok(()) | Err(crate::iommu::IommuError::AlreadyMapped) => {
                            programmed += 1;
                        }
                        Err(err) => return Err(map_iommu_error(err)),
                    }
                }
            }
            // w9-iommu-nested-shadow: on coverage carrying a first-level
            // arm, every live install also plants its shadowed FL row --
            // `gva = user_vaddr` (the first-level input), `gpa` and
            // `perms` the same claim tuple the SLPT twin just planted.
            // The consult runs once per call: a domain whose coverage
            // carries no nested arm takes the byte-identical
            // second-level-only path. A stale install skips under the
            // same generation-exact backing consult -- the pair's
            // lifecycle is unified. Failures propagate through
            // `map_iommu_error` verbatim (the not-transactional shape --
            // earlier rows persist, an idempotent re-run completes the
            // rest).
            if crate::iommu::domain_fl_capable(did) {
                let sf = self
                    .sharedframe_object(sf_id)
                    .ok_or(DmaDomainError::CapSpace("SharedFrame object missing"))?;
                for install in sf.installed().iter().flatten() {
                    if self.frame_object_at(install.frame).is_none() {
                        continue;
                    }
                    match crate::iommu::map_domain_fl(
                        bdf,
                        did,
                        crate::iommu::Gva(install.user_vaddr),
                        crate::iommu::Gpa(install.gpa),
                        install.leaf_pages as u64 * 4096,
                        crate::iommu::DmaPerms {
                            read: true,
                            write: install
                                .dma
                                .map(|d| {
                                    (d.mapping.perms & crate::dma_domain::DMA_PERM_WRITE) != 0
                                })
                                .unwrap_or_else(|| {
                                    (install.map_flags & crate::syscall::FRAME_MAP_WRITE) != 0
                                }),
                        },
                    ) {
                        Ok(()) | Err(crate::iommu::IommuError::AlreadyMapped) => {}
                        Err(err) => return Err(map_iommu_error(err)),
                    }
                }
            }
            // Every member of the bound device-set has its
            // context-table slot (re-)programmed under the domain --
            // the same legal same-domain re-point
            // `dma_domain_attach_device` runs at attach. A member's
            // refusal propagates the typed error with the window left
            // un-stamped: the F-IOMMU-1-3 consult stays armed, earlier
            // members' programs persist (the not-transactional
            // convention), and the idempotent re-run completes the
            // remaining members.
            for member in device_set.iter() {
                crate::iommu::attach_and_program_device(did, *member)
                    .map_err(map_iommu_error)?;
            }
            let mut packed_devices: heapless::Vec<u32, MAX_DMA_PROGRAMMED_DEVICES> =
                heapless::Vec::new();
            for member in device_set.iter() {
                let _ = packed_devices.push(pack_dma_device_bdf(*member));
            }
            self.sharedframe_object_mut(sf_id)
                .ok_or(DmaDomainError::CapSpace("SharedFrame object missing"))?
                .mark_dma_programmed(&packed_devices);
            Ok(programmed)
        }

        #[cfg(all(
            not(test),
            not(all(
                feature = "iommu-program",
                feature = "virtio",
                feature = "r02b-i1-logical-topology"
            ))
        ))]
        {
            let _ = (root_cnode_id, shared_cptr, device_cptr, reserved);
            return Err(DmaDomainError::UnsupportedBackend(
                "shared-frame dma program requires a host/virtio+broker profile not present in this kernel build",
            ));
        }

        // `cfg(test)` mirror: the door's cap-side gates run verbatim --
        // WRITE-held SharedFrame cap, live bound domain in a mappable
        // lifecycle, DID stamp present (pins stamp `iommu_domain`
        // directly -- the attach test-arm models the broker chain but
        // never writes one), and the VirtioDevice cap resolves through
        // `with_entry` exactly like `SYS_DMA_ATTACH_DEVICE`. The
        // hardware legs have no host fixture (the singleton manager's
        // assignment/SLPT legs cannot be planted under `cfg(test)`), so
        // the model counts the live installs whose claim rows the SLPT
        // would mirror and stamps the window -- `sharedframe_map`'s
        // commit leg then plants each install's domain row on the
        // stamped ledger, the claim record standing in for its
        // hardware twin.
        #[cfg(test)]
        {
            if reserved != 0 {
                return Err(DmaDomainError::InvalidArgument(
                    "reserved arg must be zero",
                ));
            }
            let sf_cap = self
                .lookup_slot_cap(root_cnode_id, shared_cptr)
                .ok_or(DmaDomainError::CapSpace("shared-frame cap not found"))?;
            if sf_cap.cap_type != CapType::SharedFrame || !sf_cap.has_right(CapRights::WRITE) {
                return Err(DmaDomainError::CapSpace(
                    "shared-frame dma program requires WRITE on the cap",
                ));
            }
            if sf_cap.cdt_node == CDT_NODE_NONE
                || !CDT.lock().is_valid_at(sf_cap.cdt_node, sf_cap.cdt_gen)
            {
                return Err(DmaDomainError::CdtInvalid);
            }
            if !self.cap_names_live_object(&sf_cap) {
                return Err(DmaDomainError::CapSpace(
                    "shared-frame cap names a dead object",
                ));
            }
            let sf_id = sf_cap.object_ref;
            let domain_handle = self
                .sharedframe_object(sf_id)
                .and_then(|sf| sf.dma_binding())
                .ok_or(DmaDomainError::InvalidState(
                    "shared-frame window is not dma-bound",
                ))?;
            if !self.slot_matches_handle(CapType::DmaDomain, domain_handle) {
                return Err(DmaDomainError::InvalidState(
                    "bound dma domain is dead or recycled",
                ));
            }
            let domain = self
                .dma_domain_object(domain_handle.id)
                .ok_or(DmaDomainError::CapSpace("bound DmaDomain object missing"))?;
            if !matches!(
                domain.lifecycle,
                crate::dma_domain::DmaDomainLifecycle::Created
                    | crate::dma_domain::DmaDomainLifecycle::Active
            ) {
                return Err(DmaDomainError::InvalidState(
                    "bound dma domain is not in a mappable lifecycle",
                ));
            }
            let did = domain.iommu_domain.map(crate::iommu::DmaDomainId).ok_or(
                DmaDomainError::UnsupportedBackend(
                    "bound dma domain is not iommu-stamped -- attach precedes program",
                ),
            )?;
            let device_cap = self
                .lookup_slot_cap(root_cnode_id, device_cptr)
                .ok_or(DmaDomainError::CapSpace("no device cap at cptr"))?;
            if device_cap.cap_type != CapType::VirtioDevice {
                return Err(DmaDomainError::InvalidArgument(
                    "device cap is not a VirtioDevice",
                ));
            }
            // F-VIO-1 residue: a handle whose slot was freed and reused names a
            // different device -- refuse it (see `virtio_handle_names_live_entry`).
            if !virtio_handle_names_live_entry(&device_cap) {
                return Err(DmaDomainError::InvalidState(
                    "VirtioDevice handle is stale (slot reused)",
                ));
            }
            if !device_cap.has_right(CapRights::READ) {
                return Err(DmaDomainError::NoAuthority);
            }
            let bdf = {
                let Some(inner) =
                    crate::virtio::handoff::with_entry(device_cap.object_ref, |entry| {
                        if !entry.active {
                            return None;
                        }
                        Some(entry.bdf)
                    })
                else {
                    return Err(DmaDomainError::InvalidState(
                        "VirtioDevice entry not found",
                    ));
                };
                inner.ok_or(DmaDomainError::InvalidState(
                    "VirtioDevice entry is not active",
                ))?
            };
            let programmed = {
                let sf = self
                    .sharedframe_object(sf_id)
                    .ok_or(DmaDomainError::CapSpace("SharedFrame object missing"))?;
                // The production sweep's generation-exact liveness
                // consult, mirrored -- a stale install whose backing
                // died or whose slot was recycled does not count.
                sf.installed()
                    .iter()
                    .flatten()
                    .filter(|install| self.slot_matches_handle(CapType::Frame, install.frame))
                    .count() as u64
            };
            // A-D1-11's set sweep, modeled: membership is the
            // `entry.iommu_domain` stamp -- the same evidence the pins
            // plant for every other member -- so the anchor's own stamp
            // is consulted first (production's `assignment_domain(bdf)
            // != did` refusal, mirrored: an anchor stamped to another
            // DID never mints a record). The remaining members are the
            // ACTIVE handoff entries stamped with the bound DID, and
            // an over-bound set refuses records-first exactly like the
            // production arm -- never silently truncated.
            let anchor_member =
                crate::virtio::handoff::with_entry(device_cap.object_ref, |entry| {
                    entry.iommu_domain == Some(did)
                })
                .unwrap_or(false);
            if !anchor_member {
                return Err(DmaDomainError::InvalidState(
                    "device is not attached to the window's bound dma domain",
                ));
            }
            if crate::virtio::handoff::devices_in_iommu_domain(did)
                .iter()
                .flatten()
                .count()
                > MAX_DMA_PROGRAMMED_DEVICES
            {
                return Err(DmaDomainError::InvalidState(
                    "bound device-set exceeds the program record bound",
                ));
            }
            // w9-iommu-nested-shadow: the FL leg runs the REAL
            // machinery under test -- the shadow ledger is pure
            // record-keeping, so the cfg(test) mirror calls the same
            // `map_domain_fl` production does (the hardware leg that
            // has no fixture is the FLPT leaf write, parked inside the
            // machinery itself). Pins stage the manager-side domain +
            // capable covering unit; without a fixture the consult
            // fails closed and the door is byte-identical to the
            // second-level-only path. The same generation-exact
            // backing filter as `programmed`'s count decides which
            // installs plant.
            if crate::iommu::domain_fl_capable(did) {
                let sf = self
                    .sharedframe_object(sf_id)
                    .ok_or(DmaDomainError::CapSpace("SharedFrame object missing"))?;
                for install in sf.installed().iter().flatten() {
                    if !self.slot_matches_handle(CapType::Frame, install.frame) {
                        continue;
                    }
                    match crate::iommu::map_domain_fl(
                        bdf,
                        did,
                        crate::iommu::Gva(install.user_vaddr),
                        crate::iommu::Gpa(install.gpa),
                        install.leaf_pages as u64 * 4096,
                        crate::iommu::DmaPerms {
                            read: true,
                            write: install
                                .dma
                                .map(|d| {
                                    (d.mapping.perms & crate::dma_domain::DMA_PERM_WRITE) != 0
                                })
                                .unwrap_or_else(|| {
                                    (install.map_flags & crate::syscall::FRAME_MAP_WRITE) != 0
                                }),
                        },
                    ) {
                        Ok(()) | Err(crate::iommu::IommuError::AlreadyMapped) => {}
                        Err(err) => return Err(map_iommu_error(err)),
                    }
                }
            }
            let mut packed_devices: heapless::Vec<u32, MAX_DMA_PROGRAMMED_DEVICES> =
                heapless::Vec::new();
            let _ = packed_devices.push(pack_dma_device_bdf(bdf));
            for member in crate::virtio::handoff::devices_in_iommu_domain(did)
                .iter()
                .flatten()
            {
                if *member != bdf {
                    let _ = packed_devices.push(pack_dma_device_bdf(*member));
                }
            }
            self.sharedframe_object_mut(sf_id)
                .ok_or(DmaDomainError::CapSpace("SharedFrame object missing"))?
                .mark_dma_programmed(&packed_devices);
            Ok(programmed)
        }
    }

    /// A-D1-9 `SYS_SHAREDFRAME_DMA_UNBIND` -- the lifecycle counterpart
    /// to `sharedframe_dma_program`: drain the hardware legs the
    /// program door planted so a window's DMA footprint can be
    /// retracted without tearing the window or its claim-ledger
    /// binding down. `shared_cptr` must carry WRITE; `reserved` and
    /// `reserved_in` must both be 0 -- `reserved` is the unused RSI
    /// selector (the window's recorded device is the program
    /// provenance, so no selector re-resolves at teardown: a
    /// detached device cannot be re-looked-up, and the door must
    /// still drain what a since-detached device left programmed)
    /// and `reserved_in` is the RDX in-word the installs-drained
    /// count overwrites on return. The window must be
    /// dma-bound and the bound domain must be live, in a mappable
    /// lifecycle, and DID-stamped -- the same provenance gates the
    /// program door runs. Under one hold the door then unmaps every
    /// live install's SLPT twin off the bound domain
    /// (`unmap_domain_iova`'s drain-by-record -- an absent twin is a
    /// no-op), clears the window's recorded device LAST so a mid-door
    /// refusal leaves the proof armed and a re-run completes the
    /// drain, and returns the records drained. The claim-ledger rows
    /// (`DmaDomainObject.mappings`, `install.dma`,
    /// `frame.dma_ref_count`) stay -- the window remains dma-bound and
    /// a re-program re-plants the twins from the same claims. The
    /// authorized iova span and the device↔domain attachment also
    /// stay: the authority range is append-only (no deauthorize
    /// exists) and the context-table slot is the
    /// `SYS_DMA_ATTACH/DETACH_DEVICE` pair's lifecycle, not this
    /// window-scoped door's. Idempotent -- an unprogrammed window
    /// drains nothing and returns 0.
    ///
    /// The error alphabet is the DMA family's (`DmaDomainError`
    /// `as_return_code`): `SYS_ERR_DMA_UNSUPPORTED` when the build
    /// carries no `iommu-program`/`virtio` program leg or the bound
    /// domain is unstamped; `SYS_ERR_DMA_DENIED` for the cap,
    /// lifecycle, and binding gates.
    pub(crate) fn sharedframe_dma_unbind(
        &mut self,
        root_cnode: ObjectHandle,
        shared_cptr: u64,
        reserved: u64,
        reserved_in: u64,
    ) -> Result<u64, DmaDomainError> {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(DmaDomainError::CapSpace("CSpace root is dead or recycled"));
        }
        let root_cnode_id = root_cnode.id;

        #[cfg(all(
            not(test),
            feature = "iommu-program",
            feature = "virtio",
            feature = "r02b-i1-logical-topology"
        ))]
        {
            if reserved != 0 || reserved_in != 0 {
                return Err(DmaDomainError::InvalidArgument(
                    "reserved arg must be zero",
                ));
            }
            let sf_cap = self
                .lookup_slot_cap(root_cnode_id, shared_cptr)
                .ok_or(DmaDomainError::CapSpace("shared-frame cap not found"))?;
            if sf_cap.cap_type != CapType::SharedFrame || !sf_cap.has_right(CapRights::WRITE) {
                return Err(DmaDomainError::CapSpace(
                    "shared-frame dma unbind requires WRITE on the cap",
                ));
            }
            if sf_cap.cdt_node == CDT_NODE_NONE
                || !CDT.lock().is_valid_at(sf_cap.cdt_node, sf_cap.cdt_gen)
            {
                return Err(DmaDomainError::CdtInvalid);
            }
            if !self.cap_names_live_object(&sf_cap) {
                return Err(DmaDomainError::CapSpace(
                    "shared-frame cap names a dead object",
                ));
            }
            let sf_id = sf_cap.object_ref;
            let domain_handle = self
                .sharedframe_object(sf_id)
                .and_then(|sf| sf.dma_binding())
                .ok_or(DmaDomainError::InvalidState(
                    "shared-frame window is not dma-bound",
                ))?;
            if !self.slot_matches_handle(CapType::DmaDomain, domain_handle) {
                return Err(DmaDomainError::InvalidState(
                    "bound dma domain is dead or recycled",
                ));
            }
            let domain = self
                .dma_domain_object(domain_handle.id)
                .ok_or(DmaDomainError::CapSpace("bound DmaDomain object missing"))?;
            if !matches!(
                domain.lifecycle,
                crate::dma_domain::DmaDomainLifecycle::Created
                    | crate::dma_domain::DmaDomainLifecycle::Active
            ) {
                return Err(DmaDomainError::InvalidState(
                    "bound dma domain is not in a mappable lifecycle",
                ));
            }
            // The stamped DID is the only hardware-domain provenance --
            // a never-attached domain has no second-level page table
            // to drain. `unmap_domain_iova` is drain-by-record: the
            // claim tuple (iova, len) the commit leg recorded IS the
            // removal key -- the drain consults no device assignment,
            // so the door drains what a since-detached device left
            // programmed. An absent twin (a domain-side release that
            // freed the row already) is a no-op; a drained record
            // counts.
            let did = domain.iommu_domain.map(crate::iommu::DmaDomainId).ok_or(
                DmaDomainError::UnsupportedBackend(
                    "bound dma domain is not iommu-stamped -- attach precedes unbind",
                ),
            )?;
            // Idempotent: nothing was programmed -- and twins can only
            // exist under the program proof -- so an unprogrammed
            // window drains nothing.
            let programmed = self
                .sharedframe_object(sf_id)
                .and_then(|sf| sf.dma_programmed_device());
            if programmed.is_none() {
                return Ok(0);
            }
            let mut drained = 0u64;
            {
                let sf = self
                    .sharedframe_object(sf_id)
                    .ok_or(DmaDomainError::CapSpace("SharedFrame object missing"))?;
                for install in sf.installed().iter().flatten() {
                    let Some(dma) = &install.dma else {
                        continue;
                    };
                    match crate::iommu::unmap_domain_iova(
                        did,
                        crate::iommu::Iova(dma.mapping.iova),
                        dma.mapping.len,
                    ) {
                        Ok(Some(_)) => drained += 1,
                        Ok(None) => {}
                        Err(err) => return Err(map_iommu_error(err)),
                    }
                    // w9-iommu-nested-shadow: the shadowed first-level
                    // twin drains in the same hold, by the same claim
                    // tuple `(gpa, len)` -- drain-by-record, never
                    // capability-gated (F-IOMMU-1-13 mirrored: the
                    // subtractive op must also cover records planted
                    // before coverage re-pointed off a nested arm).
                    match crate::iommu::unmap_domain_fl(
                        did,
                        crate::iommu::Gpa(dma.mapping.iova),
                        dma.mapping.len,
                    ) {
                        Ok(_) => {}
                        Err(err) => return Err(map_iommu_error(err)),
                    }
                }
            }
            // The program proof clears LAST under the hold -- a mid-door
            // refusal leaves it armed, the drained twins stay drained,
            // and a re-run completes the drain against the same claim
            // rows.
            self.sharedframe_object_mut(sf_id)
                .ok_or(DmaDomainError::CapSpace("SharedFrame object missing"))?
                .clear_dma_programmed();
            Ok(drained)
        }

        #[cfg(all(
            not(test),
            not(all(
                feature = "iommu-program",
                feature = "virtio",
                feature = "r02b-i1-logical-topology"
            ))
        ))]
        {
            let _ = (root_cnode_id, shared_cptr, reserved, reserved_in);
            return Err(DmaDomainError::UnsupportedBackend(
                "shared-frame dma unbind requires a host/virtio+broker profile not present in this kernel build",
            ));
        }

        // `cfg(test)` mirror: the door's cap-side gates run verbatim --
        // WRITE-held SharedFrame cap, live bound domain in a mappable
        // lifecycle, DID stamp present. The hardware drain has no host
        // fixture (the singleton manager's SLPT records cannot be
        // planted under `cfg(test)`), so the model counts the live
        // installs whose recorded claim tuple still stands in the
        // bound domain's `mappings` ledger -- the cap-side stand-in
        // for the manager record `unmap_domain_iova` finds, so a
        // domain-holder `SYS_DMA_UNMAP` retirement (row gone,
        // window-side `install.dma` unreachable from that door)
        // no-ops exactly like production's `Ok(None)` skip -- then
        // clears the window's program proof.
        #[cfg(test)]
        {
            if reserved != 0 || reserved_in != 0 {
                return Err(DmaDomainError::InvalidArgument(
                    "reserved arg must be zero",
                ));
            }
            let sf_cap = self
                .lookup_slot_cap(root_cnode_id, shared_cptr)
                .ok_or(DmaDomainError::CapSpace("shared-frame cap not found"))?;
            if sf_cap.cap_type != CapType::SharedFrame || !sf_cap.has_right(CapRights::WRITE) {
                return Err(DmaDomainError::CapSpace(
                    "shared-frame dma unbind requires WRITE on the cap",
                ));
            }
            if sf_cap.cdt_node == CDT_NODE_NONE
                || !CDT.lock().is_valid_at(sf_cap.cdt_node, sf_cap.cdt_gen)
            {
                return Err(DmaDomainError::CdtInvalid);
            }
            if !self.cap_names_live_object(&sf_cap) {
                return Err(DmaDomainError::CapSpace(
                    "shared-frame cap names a dead object",
                ));
            }
            let sf_id = sf_cap.object_ref;
            let domain_handle = self
                .sharedframe_object(sf_id)
                .and_then(|sf| sf.dma_binding())
                .ok_or(DmaDomainError::InvalidState(
                    "shared-frame window is not dma-bound",
                ))?;
            if !self.slot_matches_handle(CapType::DmaDomain, domain_handle) {
                return Err(DmaDomainError::InvalidState(
                    "bound dma domain is dead or recycled",
                ));
            }
            let domain = self
                .dma_domain_object(domain_handle.id)
                .ok_or(DmaDomainError::CapSpace("bound DmaDomain object missing"))?;
            if !matches!(
                domain.lifecycle,
                crate::dma_domain::DmaDomainLifecycle::Created
                    | crate::dma_domain::DmaDomainLifecycle::Active
            ) {
                return Err(DmaDomainError::InvalidState(
                    "bound dma domain is not in a mappable lifecycle",
                ));
            }
            if domain.iommu_domain.is_none() {
                return Err(DmaDomainError::UnsupportedBackend(
                    "bound dma domain is not iommu-stamped -- attach precedes unbind",
                ));
            }
            // Idempotent -- mirrors the production proof check: an
            // unprogrammed window drains nothing.
            if self
                .sharedframe_object(sf_id)
                .and_then(|sf| sf.dma_programmed_device())
                .is_none()
            {
                return Ok(0);
            }
            let drained = {
                let sf = self
                    .sharedframe_object(sf_id)
                    .ok_or(DmaDomainError::CapSpace("SharedFrame object missing"))?;
                // The production drain keys on the claim tuple --
                // mirrored against the live claim ledger: an install
                // counts iff its recorded `DmaMapping` still stands
                // in `domain.mappings` (a domain-holder
                // `SYS_DMA_UNMAP` retires the row -- the absent twin
                // no-ops, matching production's `Ok(None)` skip).
                sf.installed()
                    .iter()
                    .flatten()
                    .filter(|install| {
                        install.dma.as_ref().is_some_and(|dma| {
                            domain.mappings.iter().any(|m| *m == dma.mapping)
                        })
                    })
                    .count() as u64
            };
            // w9-iommu-nested-shadow: the FL twin drains under the same
            // hold through the real `unmap_domain_fl` (the ledger is
            // pure record -- pins may stage a manager-side domain and
            // observe the drain). The only absorbed class is
            // `DomainNotFound`: pins that never staged a manager domain
            // take the same absent-twin skip the SL model's `Ok(None)`
            // arm mirrors. Every other class propagates through
            // `map_iommu_error` -- the production arm's typed surface
            // verbatim. Never capability-gated.
            {
                let did = crate::iommu::DmaDomainId(domain.iommu_domain.expect("stamped above"));
                let sf = self
                    .sharedframe_object(sf_id)
                    .ok_or(DmaDomainError::CapSpace("SharedFrame object missing"))?;
                for install in sf.installed().iter().flatten() {
                    let Some(dma) = &install.dma else {
                        continue;
                    };
                    match crate::iommu::unmap_domain_fl(
                        did,
                        crate::iommu::Gpa(dma.mapping.iova),
                        dma.mapping.len,
                    ) {
                        Ok(_) => {}
                        Err(crate::iommu::IommuError::DomainNotFound) => {}
                        Err(err) => return Err(map_iommu_error(err)),
                    }
                }
            }
            self.sharedframe_object_mut(sf_id)
                .ok_or(DmaDomainError::CapSpace("SharedFrame object missing"))?
                .clear_dma_programmed();
            Ok(drained)
        }
    }

    /// A-D1-12 `SYS_SHAREDFRAME_DMA_WIDEN` -- widen a live bound
    /// window's domain-visibility ceiling on its live binding (the
    /// A-D1-10 named out-of-scope residual: "Widening a bound
    /// window's domain visibility on a live binding -- refused by
    /// design"). RDI = shared-frame CPtr (WRITE -- the same gate every
    /// window-mutating door carries). RSI = `widen_perms`, the new
    /// ceiling word over `DMA_PERM_READ | DMA_PERM_WRITE` -- the same
    /// mask alphabet row 79's RDX carries: 0 is the unrestricted
    /// `R | W` default, nonzero narrows to the mask's alphabet, and
    /// bits outside it refuse `InvalidArgument` before any binding
    /// state is consulted. RDX = 0 reserved-in / installs replanted
    /// out.
    ///
    /// The compare is over effective masks (`0 ≡ R | W`): identical
    /// ⇒ `Ok(0)` idempotent; a word that drops a currently-held bit --
    /// narrowing or disjoint -- refuses before any record moves
    /// (narrowing stays with row 79's strict-subset installs-free
    /// re-bind); otherwise the new word strictly widens the recorded
    /// ceiling. The ceiling re-stamps FIRST -- every planted row is
    /// ⊆ the ceiling at every commit -- then each live install's
    /// record + the domain-side ledger row it planted widen in
    /// lockstep to `install_perms & new_ceiling` (the install's own
    /// post-demote rights still cap the row -- widening never
    /// resurrects a protect-demoted bit), and the SLPT twin drains
    /// and replants through the recorded device-set so hardware
    /// visibility lands in the same hold as the ledger rewrite.
    pub(crate) fn sharedframe_dma_widen(
        &mut self,
        root_cnode: ObjectHandle,
        shared_cptr: u64,
        widen_perms: u64,
        reserved: u64,
    ) -> Result<u64, VmmError> {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(VmmError::CapSpace("CSpace root is dead or recycled"));
        }
        let root_cnode_id = root_cnode.id;
        let sf_cap = self
            .lookup_slot_cap(root_cnode_id, shared_cptr)
            .ok_or(VmmError::CapSpace("shared-frame cap not found"))?;
        if sf_cap.cap_type != CapType::SharedFrame || !sf_cap.has_right(CapRights::WRITE) {
            return Err(VmmError::CapSpace(
                "shared-frame dma widen requires WRITE on the cap",
            ));
        }
        if sf_cap.cdt_node == CDT_NODE_NONE
            || !CDT.lock().is_valid_at(sf_cap.cdt_node, sf_cap.cdt_gen)
        {
            return Err(VmmError::CdtInvalid);
        }
        if !self.cap_names_live_object(&sf_cap) {
            return Err(VmmError::CapSpace("shared-frame cap names a dead object"));
        }
        // `widen_perms` is a rights word over `DMA_PERM_READ |
        // DMA_PERM_WRITE` -- bits outside the mask are malformed input
        // and refuse before any binding state is consulted.
        if (widen_perms
            & !((crate::dma_domain::DMA_PERM_READ | crate::dma_domain::DMA_PERM_WRITE) as u64))
            != 0
        {
            return Err(VmmError::InvalidArgument(
                "shared-frame dma widen perms outside the DMA_PERM mask",
            ));
        }
        if reserved != 0 {
            return Err(VmmError::InvalidArgument("reserved arg must be zero"));
        }
        let sf_id = sf_cap.object_ref;
        let domain_handle = self
            .sharedframe_object(sf_id)
            .and_then(|sf| sf.dma_binding())
            .ok_or(VmmError::InvalidMapping(
                "shared-frame window is not dma-bound",
            ))?;
        if !self.slot_matches_handle(CapType::DmaDomain, domain_handle) {
            return Err(VmmError::InvalidMapping(
                "bound dma domain is dead or recycled",
            ));
        }
        if !matches!(
            self.dma_domain_object(domain_handle.id)
                .ok_or(VmmError::CapSpace("bound DmaDomain object missing"))?
                .lifecycle,
            crate::dma_domain::DmaDomainLifecycle::Created
                | crate::dma_domain::DmaDomainLifecycle::Active
        ) {
            return Err(VmmError::InvalidMapping(
                "bound dma domain is not in a mappable lifecycle",
            ));
        }
        // Effective-mask compare (`0 ≡ R | W`): identical ⇒ Ok(0)
        // idempotent; a word that drops a held bit refuses (narrowing
        // is row 79's installs-free re-bind discipline); else the new
        // word strictly widens the recorded ceiling.
        let new_perms_u8 = widen_perms as u8;
        let current_eff = match self
            .sharedframe_object(sf_id)
            .ok_or(VmmError::CapSpace("SharedFrame object missing"))?
            .dma_bind_perms()
        {
            0 => crate::dma_domain::DMA_PERM_READ | crate::dma_domain::DMA_PERM_WRITE,
            v => v,
        };
        let new_eff = match new_perms_u8 {
            0 => crate::dma_domain::DMA_PERM_READ | crate::dma_domain::DMA_PERM_WRITE,
            v => v,
        };
        if new_eff == current_eff {
            return Ok(0);
        }
        if (current_eff & !new_eff) != 0 {
            return Err(VmmError::InvalidMapping(
                "shared-frame dma widen may only widen bound perms",
            ));
        }
        // The installs whose planted row the widen actually grows --
        // collected before the ceiling re-stamps so the sf borrow
        // never spans a mutating consult.
        let mut targets: heapless::Vec<SharedInstall, MAX_SHARED_INSTALLS> =
            heapless::Vec::new();
        {
            let sf = self
                .sharedframe_object(sf_id)
                .ok_or(VmmError::CapSpace("SharedFrame object missing"))?;
            for opt in sf.installed().iter() {
                if let Some(m) = opt {
                    if let Some(dma) = m.dma {
                        if dma.domain != domain_handle {
                            continue;
                        }
                        let mut install_perms = crate::dma_domain::DMA_PERM_READ;
                        if (m.map_flags & crate::syscall::FRAME_MAP_WRITE) != 0 {
                            install_perms |= crate::dma_domain::DMA_PERM_WRITE;
                        }
                        if (install_perms & new_eff) != dma.mapping.perms {
                            let _ = targets.push(*m);
                        }
                    }
                }
            }
        }
        // Records-first ordering: the ceiling re-stamps BEFORE any
        // row moves, so every planted row is ⊆ the ceiling at every
        // commit -- a hardware row never out-grants the window's
        // recorded bound.
        self.sharedframe_object_mut(sf_id)
            .ok_or(VmmError::CapSpace("SharedFrame object missing"))?
            .bind_dma_domain(domain_handle, new_perms_u8);
        let mut replanted = 0u64;
        for &m in targets.iter() {
            let mut install_perms = crate::dma_domain::DMA_PERM_READ;
            if (m.map_flags & crate::syscall::FRAME_MAP_WRITE) != 0 {
                install_perms |= crate::dma_domain::DMA_PERM_WRITE;
            }
            let new_row_perms = install_perms & new_eff;
            let Some(old_row) = m.dma.map(|dma| dma.mapping) else {
                continue;
            };
            if self.frame_object_at(m.frame).is_none() {
                // Dead backing -- the install's own unmap/destroy
                // cascade owns the drain; the paired records stay
                // untouched for the reclaim sweep.
                continue;
            }
            if let Some(sf) = self.sharedframe_object_mut(sf_id) {
                sf.update_install_dma_perms(m, m.map_flags, new_row_perms);
            }
            // The domain-side ledger row is rewritten in place by
            // the exact claim tuple -- hardware visibility mirrors
            // the ledger, so the twin legs only run when the row the
            // record claims is actually found.
            let (row_found, stamped_did) = self
                .dma_domain_object_mut(domain_handle.id)
                .map(|domain| {
                    (
                        domain
                            .mappings
                            .iter_mut()
                            .find(|row| **row == old_row)
                            .map(|row| row.perms = new_row_perms)
                            .is_some(),
                        domain.iommu_domain,
                    )
                })
                .unwrap_or((false, None));
            let _ = (row_found, stamped_did);
            // F-SD-3 (corr-w25-space-doors): the ledger row restamped
            // to the widened word BEFORE the hardware twins moved --
            // a leg that cannot complete restores the OLD word on the
            // ledger row and the install mirror, so the mid-window
            // restamp never out-grants the row a device actually
            // carries. `moved` latches off on the first failed leg; a
            // later leg then maintains the OLD word (`eff_perms`) so
            // both twins agree with the row.
            #[allow(unused_mut)]
            let mut moved = row_found;
            #[cfg(all(feature = "iommu-program", not(test)))]
            if row_found {
                if let Some(did) = stamped_did {
                    let members = self
                        .sharedframe_object(sf_id)
                        .map(|sf| sf.dma_programmed_devices())
                        .unwrap_or([None; MAX_DMA_PROGRAMMED_DEVICES]);
                    if members.iter().any(|member| member.is_some()) {
                        let did = crate::iommu::DmaDomainId(did);
                        // Drain then replant at the widened word --
                        // the same two-step `narrow_shared_dma_claim`
                        // runs, through the first still-assigned
                        // member of the recorded device-set
                        // (`PermissionDenied` falls through to the
                        // next member, every other error fails
                        // closed): the twin is derived state over the
                        // ledger row, and the re-plant lands in the
                        // same hold so a device never observes a
                        // widened row the ledger does not carry.
                        // F-SD-3: a refused drain keeps the ledger's
                        // OLD word; a refused re-plant restores the
                        // old word and best-effort re-plants the old
                        // tuple -- record, ledger, and twin never
                        // straddle.
                        let drained = match crate::iommu::unmap_domain_iova(
                            did,
                            crate::iommu::Iova(old_row.iova),
                            old_row.len,
                        ) {
                            Ok(_)
                            | Err(crate::iommu::IommuError::UnsupportedMapping)
                            | Err(crate::iommu::IommuError::DomainNotFound) => true,
                            Err(err) => {
                                crate::serial_println!(
                                    "[CAP] dma widen residue: slpt drain {err:?} at iova={:#x}",
                                    old_row.iova
                                );
                                false
                            }
                        };
                        if !drained {
                            self.restore_shared_dma_word(
                                sf_id,
                                domain_handle,
                                m,
                                m.map_flags,
                                old_row,
                            );
                            moved = false;
                        } else {
                            let mut plant_failed = false;
                            if let Some(hpa) = self
                                .frame_object_at(m.frame)
                                .map(|f| f.phys_base().as_u64())
                            {
                                for member in members.iter().flatten() {
                                    match crate::iommu::map_domain_iova(
                                        unpack_dma_device_bdf(*member),
                                        did,
                                        crate::iommu::Iova(old_row.iova),
                                        crate::iommu::Hpa(hpa),
                                        old_row.len,
                                        crate::iommu::DmaPerms {
                                            read: (new_row_perms
                                                & crate::dma_domain::DMA_PERM_READ)
                                                != 0,
                                            write: (new_row_perms
                                                & crate::dma_domain::DMA_PERM_WRITE)
                                                != 0,
                                        },
                                    ) {
                                        Ok(()) => break,
                                        Err(crate::iommu::IommuError::PermissionDenied) => {
                                            continue
                                        }
                                        Err(err) => {
                                            crate::serial_println!(
                                                "[CAP] dma widen residue: slpt replant {err:?} at iova={:#x}",
                                                old_row.iova
                                            );
                                            plant_failed = true;
                                            break;
                                        }
                                    }
                                }
                            }
                            if plant_failed {
                                self.restore_shared_dma_word(
                                    sf_id,
                                    domain_handle,
                                    m,
                                    m.map_flags,
                                    old_row,
                                );
                                // The drain landed but the widened
                                // re-plant did not -- best-effort
                                // re-plant the OLD word through the
                                // recorded device-set so the twin
                                // agrees with the restored row.
                                if let Some(hpa) = self
                                    .frame_object_at(m.frame)
                                    .map(|f| f.phys_base().as_u64())
                                {
                                    for member in members.iter().flatten() {
                                        match crate::iommu::map_domain_iova(
                                            unpack_dma_device_bdf(*member),
                                            did,
                                            crate::iommu::Iova(old_row.iova),
                                            crate::iommu::Hpa(hpa),
                                            old_row.len,
                                            crate::iommu::DmaPerms {
                                                read: (old_row.perms
                                                    & crate::dma_domain::DMA_PERM_READ)
                                                    != 0,
                                                write: (old_row.perms
                                                    & crate::dma_domain::DMA_PERM_WRITE)
                                                    != 0,
                                            },
                                        ) {
                                            Ok(()) => break,
                                            Err(crate::iommu::IommuError::PermissionDenied) => {
                                                continue
                                            }
                                            Err(err) => {
                                                crate::serial_println!(
                                                    "[CAP] dma widen residue: slpt restore {err:?} at iova={:#x}",
                                                    old_row.iova
                                                );
                                                break;
                                            }
                                        }
                                    }
                                }
                                moved = false;
                            }
                        }
                    }
                }
            }
            // w9-iommu-nested-shadow (corr F-W9INS-REV-1): the shadowed
            // first-level record moves in lockstep with the claim row
            // it mirrors -- drain-by-record `(gpa, len)` at the
            // pre-widen tuple, then re-plant at the widened word
            // through the first still-assigned member of the recorded
            // device-set (the SL leg's member semantics verbatim:
            // `PermissionDenied` falls through to the next member,
            // every other error fails closed). `gva = user_vaddr` is
            // the first-level input. The `domain_fl_capable` consult
            // gates only the re-plant -- a drain still runs whenever a
            // ledger exists (records planted under an earlier capable
            // coverage must retire too).
            #[cfg(any(feature = "iommu-program", test))]
            if row_found {
                if let Some(did) = stamped_did {
                    let did = crate::iommu::DmaDomainId(did);
                    let members = self
                        .sharedframe_object(sf_id)
                        .map(|sf| sf.dma_programmed_devices())
                        .unwrap_or([None; MAX_DMA_PROGRAMMED_DEVICES]);
                    if members.iter().any(|member| member.is_some()) {
                        // F-SD-3: the word this leg maintains -- the
                        // widened word only while every earlier leg
                        // moved; after a failed leg the FL twin keeps
                        // (or returns to) the OLD word so both twins
                        // agree with the row.
                        let eff_perms = if moved {
                            new_row_perms
                        } else {
                            old_row.perms
                        };
                        let drained = match crate::iommu::unmap_domain_fl(
                            did,
                            crate::iommu::Gpa(old_row.iova),
                            old_row.len,
                        ) {
                            Ok(_)
                            | Err(crate::iommu::IommuError::UnsupportedMapping)
                            | Err(crate::iommu::IommuError::DomainNotFound) => true,
                            Err(err) => {
                                crate::serial_println!(
                                    "[CAP] dma widen residue: fl drain {err:?} at gpa={:#x}",
                                    old_row.iova
                                );
                                false
                            }
                        };
                        if !drained {
                            self.restore_shared_dma_word(
                                sf_id,
                                domain_handle,
                                m,
                                m.map_flags,
                                old_row,
                            );
                            moved = false;
                        } else if crate::iommu::domain_fl_capable(did) {
                            let mut plant_failed = false;
                            for member in members.iter().flatten() {
                                match crate::iommu::map_domain_fl(
                                    unpack_dma_device_bdf(*member),
                                    did,
                                    crate::iommu::Gva(m.user_vaddr),
                                    crate::iommu::Gpa(old_row.iova),
                                    old_row.len,
                                    crate::iommu::DmaPerms {
                                        read: (eff_perms
                                            & crate::dma_domain::DMA_PERM_READ)
                                            != 0,
                                        write: (eff_perms
                                            & crate::dma_domain::DMA_PERM_WRITE)
                                            != 0,
                                    },
                                ) {
                                    Ok(()) => break,
                                    Err(crate::iommu::IommuError::PermissionDenied) => {
                                        continue
                                    }
                                    Err(err) => {
                                        crate::serial_println!(
                                            "[CAP] dma widen residue: fl replant {err:?} at gpa={:#x}",
                                            old_row.iova
                                        );
                                        plant_failed = true;
                                        break;
                                    }
                                }
                            }
                            if plant_failed {
                                self.restore_shared_dma_word(
                                    sf_id,
                                    domain_handle,
                                    m,
                                    m.map_flags,
                                    old_row,
                                );
                                moved = false;
                                // Re-plant the OLD word on the FL
                                // twin -- and on the SLPT twin, which
                                // may have planted the widened word
                                // before this leg refused.
                                if crate::iommu::domain_fl_capable(did) {
                                    for member in members.iter().flatten() {
                                        match crate::iommu::map_domain_fl(
                                            unpack_dma_device_bdf(*member),
                                            did,
                                            crate::iommu::Gva(m.user_vaddr),
                                            crate::iommu::Gpa(old_row.iova),
                                            old_row.len,
                                            crate::iommu::DmaPerms {
                                                read: (old_row.perms
                                                    & crate::dma_domain::DMA_PERM_READ)
                                                    != 0,
                                                write: (old_row.perms
                                                    & crate::dma_domain::DMA_PERM_WRITE)
                                                    != 0,
                                            },
                                        ) {
                                            Ok(()) => break,
                                            Err(crate::iommu::IommuError::PermissionDenied) => {
                                                continue
                                            }
                                            Err(err) => {
                                                crate::serial_println!(
                                                    "[CAP] dma widen residue: fl restore {err:?} at gpa={:#x}",
                                                    old_row.iova
                                                );
                                                break;
                                            }
                                        }
                                    }
                                }
                                #[cfg(all(feature = "iommu-program", not(test)))]
                                if let Some(hpa) = self
                                    .frame_object_at(m.frame)
                                    .map(|f| f.phys_base().as_u64())
                                {
                                    for member in members.iter().flatten() {
                                        match crate::iommu::map_domain_iova(
                                            unpack_dma_device_bdf(*member),
                                            did,
                                            crate::iommu::Iova(old_row.iova),
                                            crate::iommu::Hpa(hpa),
                                            old_row.len,
                                            crate::iommu::DmaPerms {
                                                read: (old_row.perms
                                                    & crate::dma_domain::DMA_PERM_READ)
                                                    != 0,
                                                write: (old_row.perms
                                                    & crate::dma_domain::DMA_PERM_WRITE)
                                                    != 0,
                                            },
                                        ) {
                                            Ok(()) => break,
                                            Err(crate::iommu::IommuError::PermissionDenied) => {
                                                continue
                                            }
                                            Err(err) => {
                                                crate::serial_println!(
                                                    "[CAP] dma widen residue: slpt restore {err:?} at iova={:#x}",
                                                    old_row.iova
                                                );
                                                break;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if row_found && moved {
                replanted += 1;
            }
        }
        Ok(replanted)
    }

    /// A-D1-8: the window's live descendants -- every `SharedFrame`
    /// object whose recorded parent handle resolves transitively to
    /// `root`, generation-exact at each hop so a recycled ancestor
    /// slot never inherits the dead parent's children. The fixpoint
    /// walk is bounded by the registry table (a corrupted link can
    /// never spin), and the scope carries object handles, not ids, so
    /// each descendant's own liveness consults stay exact.
    fn sharedframe_descendants(
        &self,
        root: ObjectHandle,
    ) -> heapless::Vec<ObjectHandle, MAX_REGISTRY_SHARED_FRAMES> {
        let mut descendants: heapless::Vec<ObjectHandle, MAX_REGISTRY_SHARED_FRAMES> =
            heapless::Vec::new();
        let mut grew = true;
        while grew {
            grew = false;
            for idx in 0..MAX_REGISTRY_SHARED_FRAMES {
                let Some(slot) = self.shared_frames.get(idx) else {
                    continue;
                };
                let Some(obj) = slot.object.as_ref() else {
                    continue;
                };
                let id = (idx + 1) as u64;
                if id == root.id || descendants.iter().any(|h| h.id == id) {
                    continue;
                }
                let in_scope = obj
                    .parent()
                    .is_some_and(|p| p == root || descendants.iter().any(|h| *h == p));
                if in_scope {
                    let _ = descendants.push(ObjectHandle {
                        id,
                        generation: slot.generation,
                    });
                    grew = true;
                }
            }
        }
        descendants
    }

    /// A-D1-8: the narrowed bound a window carries at `gpa` -- the
    /// entry is keyed by the window's generation-exact handle, so a
    /// dead or recycled window's records can never consult-match.
    /// F-CAP2-1: bounds are extent-keyed -- `gpa` is covered when it
    /// lands inside a demoted leaf's recorded extent, and every
    /// covering entry intersects into the result (demote-only fold).
    fn narrowed_bound_for(&self, owner: ObjectHandle, gpa: u64) -> Option<u64> {
        let mut bound = crate::syscall::FRAME_MAP_KNOWN_BITS;
        let mut hit = false;
        for b in self.shared_narrowed.iter().flatten() {
            if b.owner == owner && gpa.wrapping_sub(b.gpa) < b.leaf_pages as u64 * 4096 {
                bound &= b.flags;
                hit = true;
            }
        }
        if hit {
            Some(bound)
        } else {
            None
        }
    }

    /// A-D1-8: the bound a window id reads as carrying at `gpa` --
    /// resolves the live handle first, so a freed window's bound is
    /// gone even before the free path's eviction pass runs.
    pub(crate) fn shared_narrowed_bound(&self, sf_id: u64, gpa: u64) -> Option<u64> {
        let owner = Self::slot(&self.shared_frames, sf_id).map(|slot| ObjectHandle {
            id: sf_id,
            generation: slot.generation,
        })?;
        self.narrowed_bound_for(owner, gpa)
    }

    /// A-D1-8: intersect `flags` into the window extent's bound --
    /// demote-only, never widens. F-CAP2-1: the record is keyed by the
    /// demoted leaf's extent `(gpa, leaf_pages)`, so two protects
    /// naming different pages of one leaf intersect the same record
    /// rather than mint a second entry. A missing entry consumes a
    /// ledger slot; `false` when the ledger is full and the extent has
    /// none -- the caller refuses rather than leave an unrecorded
    /// demotion a re-widening could escape through.
    fn narrow_bound_record(
        &mut self,
        owner: ObjectHandle,
        gpa: u64,
        leaf_pages: u32,
        flags: u64,
    ) -> bool {
        for slot in self.shared_narrowed.iter_mut() {
            if let Some(b) = slot {
                if b.owner == owner && b.gpa == gpa && b.leaf_pages == leaf_pages {
                    b.flags &= flags;
                    return true;
                }
            }
        }
        for slot in self.shared_narrowed.iter_mut() {
            if slot.is_none() {
                *slot = Some(SharedNarrowBound {
                    owner,
                    gpa,
                    leaf_pages,
                    flags,
                });
                return true;
            }
        }
        false
    }

    /// A-D1-8: the effective `FRAME_MAP_*` ceiling a window carries at
    /// `gpa` -- the chain minimum over its own narrowed bound plus
    /// every live ancestor's (a gmem-derived root has no ancestors).
    /// A dead or recycled ancestor breaks the walk honestly: its
    /// ledger died with it, and only the live chain constrains the
    /// page. Bounded by the registry table so a corrupted link can
    /// never spin. F-W5RN-REV-1: the consult is covering-leaf granular
    /// -- `leaf_pages` names the install's covered page count, and every
    /// bound entry whose extent intersects `[gpa, gpa +
    /// leaf_pages*4096)` folds into the result; F-CAP2-1 keeps the same
    /// consult working when the bound's own extent starts inside the
    /// leaf (a sub-extent re-install inside a demoted leaf is consulted
    /// too), so a bound recorded at an interior page of a huge/1 GiB
    /// extent constrains the leaf wholesale and a bound recorded for a
    /// whole leaf constrains any install inside it (a 4 KiB install
    /// covers exactly its own page -- the per-page consult collapses
    /// back to it).
    fn sharedframe_effective_bound(&self, sf_id: u64, gpa: u64, leaf_pages: u64) -> u64 {
        let mut bound = crate::syscall::FRAME_MAP_KNOWN_BITS;
        let mut current = Self::slot(&self.shared_frames, sf_id).map(|slot| ObjectHandle {
            id: sf_id,
            generation: slot.generation,
        });
        for _ in 0..MAX_REGISTRY_SHARED_FRAMES {
            let Some(h) = current else {
                break;
            };
            if !self.slot_matches_handle(CapType::SharedFrame, h) {
                break;
            }
            let Some(sf) = self.sharedframe_object(h.id) else {
                break;
            };
            // F-CAP2-1: bounds name their demoted leaf's whole extent,
            // so the consult is OVERLAP: an entry constrains the
            // install when its extent intersects any page of the
            // install's leaf -- a bound recorded for a covering leaf
            // therefore bounds a sub-extent re-install inside it, and
            // a bound at an interior page of a huge/1 GiB extent
            // constrains the leaf wholesale (wrap-safe in both
            // directions; a 4 KiB install collapses back to the
            // per-page consult).
            for b in self.shared_narrowed.iter().flatten() {
                if b.owner == h
                    && (b.gpa.wrapping_sub(gpa) < leaf_pages * 4096
                        || gpa.wrapping_sub(b.gpa) < b.leaf_pages as u64 * 4096)
                {
                    bound &= b.flags;
                }
            }
            current = sf.parent();
        }
        bound
    }

    /// A-D1-4 `SYS_SHAREDFRAME_PROTECT` -- tighten the rights of every
    /// LIVE install covering one window page. `gpa_base` names the
    /// page inside the minted span (4 KiB-aligned, `< gpa_end`);
    /// `new_flags` is the `FRAME_MAP_*` word the installs drop to.
    /// W5: the named page selects by leaf coverage -- a 4 KiB
    /// install matches only its own page (page-exact), a
    /// `SHAREDFRAME_MAP_HUGE`/`SHAREDFRAME_MAP_1G` install matches any
    /// interior page and demotes WHOLESALE (the PTE is one leaf entry;
    /// splitting a served leaf into 4 KiB records is a different
    /// feature -- no finer granularity is faked). WRITE on the sf
    /// cap is required -- the door edits translations the holder did
    /// not necessarily map, so it carries the map door's writable
    /// authority verbatim. Demote-only: the arg must be a subset of
    /// every live install's recorded flags -- widening is refused
    /// before any PTE is touched; `FRAME_MAP_EXEC` refuses outright
    /// (absent from the family mask) and read-only demotion
    /// (`FRAME_MAP_WRITE` cleared) is the honest first semantics.
    ///
    /// A-D1-8 parent-scoped narrowing arm: the in-scope set is the
    /// window chain -- the page's installs on this window AND on every
    /// live descendant window (the residual A-D1-6's errata named:
    /// install-level demotion now propagates transitively so a
    /// PROTECT'd parent's authority bounds its children's installs).
    /// The target's own installs take `new_flags` verbatim under the
    /// demote-only gate; a descendant's install demotes to
    /// `map_flags & new_flags` -- demote-only by construction, never a
    /// widening refusal source. The narrowed word lands on the
    /// target's bound ledger records-first, and `SYS_SHAREDFRAME_MAP`
    /// consults the chain minimum so the demotion can never be
    /// re-widened through unmap+map or a narrower mint.
    ///
    /// Each in-scope install runs the A-D1-1 sweep consult verbatim:
    /// a Destroyed owner drops stale paired records, a NeverRegistered
    /// one fails closed, a live registered vspace takes
    /// `reprotect_page_expect` -- the F-MM-1-8 conditional re-flag:
    /// phys-match + flag swap + Protect shootdown inside one
    /// `PAGE_TABLE_EDIT_LOCK` hold, so the VA never presents an
    /// unmapped instant a racing installer could land in. A shootdown
    /// failure marks the frame record pending and refuses with the
    /// committed demotions persisted (idempotent, re-runnable);
    /// absent/foreign leaves on live roots are stale bookkeeping --
    /// both records drop untouched. Both paired records' `map_flags`
    /// rewrite in the same pass the PTE does. Refuses when the page
    /// names no installs. Returns the installs re-protected.
    pub(crate) fn sharedframe_protect(
        &mut self,
        root_cnode: ObjectHandle,
        sf_cptr: u64,
        gpa_base: u64,
        new_flags: u64,
    ) -> Result<u64, VmmError> {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(VmmError::CapSpace("CSpace root is dead or recycled"));
        }
        let sf_cap = self
            .lookup_slot_cap(root_cnode.id, sf_cptr)
            .ok_or(VmmError::InvalidArgument("shared-frame cap not found"))?;
        if sf_cap.cap_type != CapType::SharedFrame {
            return Err(VmmError::CapSpace("capability is not a SharedFrame"));
        }
        if !sf_cap.has_right(CapRights::WRITE) {
            return Err(VmmError::CapSpace(
                "shared-frame protect requires WRITE on the cap",
            ));
        }
        Self::require_valid_cdt(&sf_cap)?;
        if !self.cap_names_live_object(&sf_cap) {
            return Err(VmmError::CapSpace("shared-frame cap is stale"));
        }
        if (new_flags & !crate::syscall::FRAME_MAP_KNOWN_BITS) != 0 {
            return Err(VmmError::InvalidArgument("unknown map flags"));
        }
        if (new_flags & crate::syscall::FRAME_MAP_EXEC) != 0 {
            return Err(VmmError::InvalidArgument(
                "shared-frame installs are never executable",
            ));
        }
        if gpa_base & 0xFFF != 0 {
            return Err(VmmError::InvalidGpa);
        }
        let sf_id = sf_cap.object_ref;

        // A-D1-8: the scope is the window chain -- this window plus
        // every live descendant window derived under it (the
        // parent-scoped narrowing arm the A-D1-6 errata named):
        // narrowing a parent's authority demotes the chain's installs
        // transitively. Handles are generation-exact, so a recycled
        // ancestor slot never inherits the dead parent's children.
        let descendants = Self::slot(&self.shared_frames, sf_id)
            .map(|slot| ObjectHandle {
                id: sf_id,
                generation: slot.generation,
            })
            .map(|h| self.sharedframe_descendants(h))
            .unwrap_or_default();

        // The gpa names a page inside THIS window's span.
        {
            let sf = self
                .sharedframe_object(sf_id)
                .ok_or(VmmError::CapSpace("shared-frame object not found"))?;
            if gpa_base < sf.gpa_base() || gpa_base >= sf.gpa_end() {
                return Err(VmmError::InvalidArgument(
                    "gpa outside the shared-frame window",
                ));
            }
        }
        // A-D1-8: refusal consults the whole chain -- the page refuses
        // only when no in-scope window carries an install.
        if self.sharedframe_page_installs(sf_id, gpa_base).is_empty()
            && !descendants
                .iter()
                .any(|h| !self.sharedframe_page_installs(h.id, gpa_base).is_empty())
        {
            return Err(VmmError::InvalidMapping(
                "window page has no installed translations",
            ));
        }

        let mut protected = 0u64;
        let mut blocked = false;
        // The chain scope iterates the target first -- the demote-only
        // gate and the bound-ledger write (records-first) run only on
        // the target's own installs, so a widening arg refuses the
        // whole call with the chain's tables untouched. A descendant's
        // installs demote to `map_flags & new_flags` -- demote-only by
        // construction, so the gate never applies to them and they
        // never write bounds of their own.
        for (sf_id, is_target) in core::iter::once((sf_id, true))
            .chain(descendants.iter().map(|h| (h.id, false)))
        {
            // In-scope set: the installs minted for THIS window page.
            let mut pending: heapless::Vec<SharedInstall, MAX_SHARED_INSTALLS> =
                heapless::Vec::new();
            {
                let Some(sf) = self.sharedframe_object(sf_id) else {
                    continue;
                };
                for opt in sf.installed().iter() {
                    if let Some(m) = opt {
                        // W5 leaf-granular selection: `gpa_base` names
                        // one window page and an install is in scope
                        // when its leaf covers that page. A 4 KiB
                        // install covers exactly one page (page-exact
                        // semantics preserved); a 2 MiB/1 GiB leaf
                        // matches any interior page and demotes
                        // WHOLESALE -- leaf granularity is the only
                        // honest shape for a served leaf.
                        if (m.gpa == gpa_base
                            || (m.gpa < gpa_base
                                && gpa_base - m.gpa < m.leaf_pages as u64 * 4096))
                            && pending.push(*m).is_err()
                        {
                            return Err(VmmError::InvalidMapping(
                                "shared-frame install walk overflowed",
                            ));
                        }
                    }
                }
            }
            if pending.is_empty() && !is_target {
                continue;
            }

            // Classify first -- read-only consults, nothing committed. The
            // demote-only gate then runs over the live set BEFORE any
            // record drops or PTE writes, so a widening arg refuses the
            // whole call with the tables untouched.
            let mut live: heapless::Vec<SharedInstall, MAX_SHARED_INSTALLS> =
                heapless::Vec::new();
            let mut stale_pairs: heapless::Vec<SharedInstall, MAX_SHARED_INSTALLS> =
                heapless::Vec::new();
            let mut stale_installs: heapless::Vec<SharedInstall, MAX_SHARED_INSTALLS> =
                heapless::Vec::new();
            let mut pending_shootdowns: heapless::Vec<SharedInstall, MAX_SHARED_INSTALLS> =
                heapless::Vec::new();
            for &m in pending.iter() {
                match crate::mm::vmm::vspace_registration_state_at(
                    m.vspace_root,
                    m.vspace_generation,
                ) {
                    crate::mm::vmm::VSpaceRegistration::Destroyed => {
                        let _ = stale_pairs.push(m);
                    }
                    crate::mm::vmm::VSpaceRegistration::NeverRegistered => {
                        // C2-N1: unproven lifecycle -- fail closed, retain.
                        blocked = true;
                    }
                    crate::mm::vmm::VSpaceRegistration::Registered => {
                        if !self.slot_matches_handle(CapType::Frame, m.frame) {
                            // Dead/recycled backing frame -- the frame's own
                            // teardown swept (or never had) the PTE; the
                            // window-side record is stale bookkeeping.
                            let _ = stale_installs.push(m);
                            continue;
                        }
                        let pending_shootdown = self
                            .frame_object(m.frame.id)
                            .map(|f| {
                                f.mappings().iter().flatten().any(|fm| {
                                    fm.vspace_root == m.vspace_root
                                        && fm.user_vaddr == m.user_vaddr
                                        && fm.shootdown_pending
                                })
                            })
                            .unwrap_or(false);
                        if pending_shootdown {
                            let _ = pending_shootdowns.push(m);
                        } else {
                            let _ = live.push(m);
                        }
                    }
                }
            }
            if is_target {
                for &m in live.iter() {
                    if (new_flags & !m.map_flags) != 0 {
                        return Err(VmmError::InvalidArgument(
                            "shared-frame protect is demote-only -- rights widening refused",
                        ));
                    }
                }
                // A-D1-8: the narrowed ceilings land on this window's
                // bound ledger BEFORE any PTE or install record moves --
                // records-first, and the ledger is what makes the
                // demotion persist past uninstalls (demote-only: a
                // second protect intersects onto the recorded bound,
                // never widens it). A full ledger refuses rather than
                // leave the demotion unrecorded -- the same honest-bound
                // refusal shape the install walk carries.
                // F-CAP2-1: the demote covers every selected leaf
                // WHOLESALE, so the persisted bounds name each demoted
                // leaf's extent -- one record per distinct in-scope
                // leaf (this window's plus every live descendant's),
                // all keyed under this window's handle so the chain
                // consult bounds every re-install inside a demoted
                // extent (descendant installs demote to their own
                // intersection word, which is the word their bound
                // records carry). The fresh-record count is checked
                // before the first write so a short ledger refuses
                // with the tables untouched.
                let mut extents: heapless::Vec<(u64, u32, u64), MAX_SHARED_NARROWED_BOUNDS> =
                    heapless::Vec::new();
                let mut extents_full = false;
                for &m in pending.iter() {
                    match extents
                        .iter()
                        .position(|&(g, l, _)| g == m.gpa && l == m.leaf_pages)
                    {
                        Some(i) => extents[i].2 &= new_flags,
                        None => {
                            if extents.push((m.gpa, m.leaf_pages, new_flags)).is_err() {
                                extents_full = true;
                            }
                        }
                    }
                }
                for h in descendants.iter() {
                    for m in self.sharedframe_page_installs(h.id, gpa_base) {
                        let flags = m.map_flags & new_flags;
                        match extents
                            .iter()
                            .position(|&(g, l, _)| g == m.gpa && l == m.leaf_pages)
                        {
                            Some(i) => extents[i].2 &= flags,
                            None => {
                                if extents.push((m.gpa, m.leaf_pages, flags)).is_err() {
                                    extents_full = true;
                                }
                            }
                        }
                    }
                }
                let owner = sf_cap.object_handle();
                let fresh = extents
                    .iter()
                    .filter(|&&(g, l, _)| {
                        !self
                            .shared_narrowed
                            .iter()
                            .flatten()
                            .any(|b| b.owner == owner && b.gpa == g && b.leaf_pages == l)
                    })
                    .count();
                let free = self
                    .shared_narrowed
                    .iter()
                    .filter(|s| s.is_none())
                    .count();
                if extents_full || fresh > free {
                    return Err(VmmError::InvalidMapping(
                        "shared-frame narrowed-bound record capacity reached",
                    ));
                }
                for &(g, l, word) in extents.iter() {
                    if !self.narrow_bound_record(owner, g, l, word) {
                        return Err(VmmError::InvalidMapping(
                            "shared-frame narrowed-bound record capacity reached",
                        ));
                    }
                }
            }

            // Dead-owner pairs are bookkeeping-only -- both records drop.
            for &m in stale_pairs.iter() {
                self.drop_shared_install_records(sf_id, m);
            }
            for &m in stale_installs.iter() {
                if let Some(sf) = self.sharedframe_object_mut(sf_id) {
                    sf.remove_install_exact(m);
                }
            }
            // A pending mark splits two honest shapes: the F-20-4 unmap leg
            // (the PTE was already cleared -- a re-driven ACK proves the last
            // stale reference is gone, so the pair drops) and this door's
            // live-leaf leg (the re-flag committed and the PTE still
            // translates to the frame -- the ACK proves the invalidation
            // landed, so the pair KEEPS the demoted word and only the mark
            // clears). Discriminate on the leaf, not the bit alone.
            for &m in pending_shootdowns.iter() {
                match crate::mm::vmm::PageTableManager::retry_vspace_shootdown(
                    m.vspace_root,
                    crate::mm::address::VirtAddr::new(m.user_vaddr),
                ) {
                    Ok(()) => {
                        let leaf_live = self
                            .frame_object(m.frame.id)
                            .map(|f| {
                                crate::mm::vmm::PageTableManager::new_for_process(
                                    m.vspace_root,
                                )
                                .translate(crate::mm::address::VirtAddr::new(
                                    m.user_vaddr,
                                )) == Some(f.phys_base())
                            })
                            .unwrap_or(false);
                        if leaf_live {
                            if let Some(frame) = self.frame_object_mut(m.frame.id) {
                                frame.clear_mapping_pending(m.vspace_root, m.user_vaddr);
                            }
                        } else {
                            self.drop_shared_install_records(sf_id, m);
                        }
                    }
                    Err(_) => blocked = true,
                }
            }
            for &m in live.iter() {
                // A-D1-8: the install's demoted word -- the target takes
                // `new_flags` verbatim; a descendant's install demotes
                // to the intersection, demote-only by construction.
                let new_flags = if is_target {
                    new_flags
                } else {
                    m.map_flags & new_flags
                };
                // The base rights word -- A-D1-7: the leaf's memory type is
                // re-derived per install inside the loop (a UC install keeps
                // UC, or WC when FRAME_MAP_WC survives the demote word), never
                // silently re-armed write-back.
                let mut pte_flags = crate::mm::vmm::PageFlags::PRESENT
                    | crate::mm::vmm::PageFlags::USER
                    | crate::mm::vmm::PageFlags::NO_EXECUTE;
                if (new_flags & crate::syscall::FRAME_MAP_WRITE) != 0 {
                    pte_flags = pte_flags | crate::mm::vmm::PageFlags::WRITABLE;
                }
                let backing = self
                    .frame_object(m.frame.id)
                    .map(|f| (f.phys_base(), f.size_bits()));
                let frame_phys = backing.map(|(p, _)| p).unwrap_or(PhysAddr::ZERO);
                // A-D1-7: a UC-resolved install's leaf keeps its memory
                // type across the demote -- WC stays WC while the demoted
                // word still arms FRAME_MAP_WC (dropping WC is itself a
                // demotion to plain UC); PAT_LARGE on a PS leaf, where
                // bit 7 is the PS bit. The leaf-size select keys on the
                // backing object's stored granularity, not m.map_flags:
                // update_install_flags rewrites the stored word through
                // FRAME_MAP_KNOWN_BITS, which SHAREDFRAME_MAP_HUGE/1G sit
                // outside -- a second protect would misread every PS
                // install as a 4 KiB leaf and arm the bit-7 PAT (the PS
                // bit itself), silently restoring write-back.
                let leaf_flags = if m.uc {
                    if (new_flags & crate::syscall::FRAME_MAP_WC) != 0 {
                        pte_flags
                            | if backing.map(|(_, sb)| sb) != Some(FRAME_OBJECT_SIZE_BITS_4K) {
                                crate::mm::vmm::PageFlags::PAT_LARGE
                            } else {
                                crate::mm::vmm::PageFlags::PAT
                            }
                    } else {
                        pte_flags
                            | crate::mm::vmm::PageFlags::NO_CACHE
                            | crate::mm::vmm::PageFlags::WRITE_THROUGH
                    }
                } else {
                    pte_flags
                };
                let mut vmm =
                    crate::mm::vmm::PageTableManager::new_for_process(m.vspace_root);
                match vmm.reprotect_page_expect(
                    crate::mm::address::VirtAddr::new(m.user_vaddr),
                    frame_phys,
                    leaf_flags,
                ) {
                    Ok(crate::mm::vmm::ExpectReprotect::Reprotected(_)) => {
                        if !self.update_shared_install_flags(sf_id, m, new_flags) {
                            // A half-matched pair means the records diverged
                            // between classify and update -- refuse the call
                            // rather than report a clean demote count.
                            blocked = true;
                        } else {
                            protected += 1;
                        }
                    }
                    Ok(crate::mm::vmm::ExpectReprotect::Absent)
                    | Ok(crate::mm::vmm::ExpectReprotect::PhysMismatch(_)) => {
                        // Stale bookkeeping on a live root -- drop both
                        // records, never touch the foreign PTE.
                        self.drop_shared_install_records(sf_id, m);
                    }
                    Err(crate::mm::vmm::UnmapError::NotMapped) => {
                        blocked = true;
                    }
                    Err(crate::mm::vmm::UnmapError::ShootdownFailed(..)) => {
                        // The re-flag COMMITTED -- the leaf is authoritative
                        // and still translating; only the acknowledged
                        // Protect shootdown is unproven. Record the
                        // committed demotion on the pair, then mark the
                        // frame record pending: pending here means
                        // "invalidation owed on a LIVE leaf" -- the pending
                        // leg discriminates leaf state before touching the
                        // pair, so the demotion survives retry-ACK instead
                        // of orphaning the translation.
                        debug_assert!(self.update_shared_install_flags(sf_id, m, new_flags));
                        if let Some(frame) = self.frame_object_mut(m.frame.id) {
                            frame.mark_mapping_pending(m.vspace_root, m.user_vaddr);
                        }
                        blocked = true;
                    }
                }
            }
        }
        if blocked {
            Err(VmmError::InvalidMapping(
                "an installed translation could not be re-protected",
            ))
        } else {
            Ok(protected)
        }
    }

    /// A-D1-8: one window's installs recorded at a page -- the same
    /// leaf-covering gather the protect in-scope walk carries, callable
    /// per window in the chain scope.
    fn sharedframe_page_installs(
        &self,
        sf_id: u64,
        gpa_base: u64,
    ) -> heapless::Vec<SharedInstall, MAX_SHARED_INSTALLS> {
        let mut pending: heapless::Vec<SharedInstall, MAX_SHARED_INSTALLS> =
            heapless::Vec::new();
        if let Some(sf) = self.sharedframe_object(sf_id) {
            for opt in sf.installed().iter() {
                if let Some(m) = opt {
                    if m.gpa == gpa_base
                        || (m.gpa < gpa_base
                            && gpa_base - m.gpa < m.leaf_pages as u64 * 4096)
                    {
                        let _ = pending.push(*m);
                    }
                }
            }
        }
        pending
    }

    /// A-D1-1: sweep one SharedFrame's install records with the same
    /// consult discipline `unmap_frame_translations` carries -- each
    /// record's (vspace_root, vspace_generation) consult classifies the
    /// owner; a live registered vspace gets translate→phys-match→unmap
    /// before BOTH records drop. `mapper` restricts the sweep to records
    /// installed by that root (the non-owner REVOKE leg); `None` sweeps
    /// all. Returns the removal count, or `Err(())` if any in-scope
    /// record could not be resolved -- the survivor stays recorded and
    /// the sweep is re-runnable.
    fn sweep_shared_installs(
        &mut self,
        sf_id: u64,
        mapper: Option<ObjectHandle>,
    ) -> Result<u32, ()> {
        let Some(sf) = self.sharedframe_object(sf_id) else {
            return Err(());
        };
        let mut pending: heapless::Vec<SharedInstall, MAX_SHARED_INSTALLS> = heapless::Vec::new();
        for opt in sf.installed().iter() {
            if let Some(m) = opt {
                if mapper.is_some_and(|who| m.mapper_cspace_root != who) {
                    continue;
                }
                if pending.push(*m).is_err() {
                    return Err(());
                }
            }
        }
        let mut removed = 0u32;
        let mut blocked = false;
        for &m in pending.iter() {
            // The backing frame must be the exact instance the install
            // resolved -- a dead or recycled slot turns the record stale:
            // the frame's own teardown already swept (or never had) the
            // translation, so drop the install record only.
            let frame_live = self.slot_matches_handle(CapType::Frame, m.frame);
            match crate::mm::vmm::vspace_registration_state_at(
                m.vspace_root,
                m.vspace_generation,
            ) {
                crate::mm::vmm::VSpaceRegistration::Destroyed => {
                    // Dead owner -- the page tables died with it; both
                    // records are stale bookkeeping.
                    self.drop_shared_install_records(sf_id, m);
                    removed += 1;
                    continue;
                }
                crate::mm::vmm::VSpaceRegistration::NeverRegistered => {
                    // C2-N1: unproven lifecycle -- fail closed, retain.
                    blocked = true;
                    continue;
                }
                crate::mm::vmm::VSpaceRegistration::Registered => {}
            }
            if !frame_live {
                if let Some(sf) = self.sharedframe_object_mut(sf_id) {
                    sf.remove_install_exact(m);
                }
                removed += 1;
                continue;
            }
            // A shootdown-pending frame record whose PTE is already
            // gone (cleared by the original unmap, or rebound away from
            // this frame) carries the F-20-4 contract -- re-drive the
            // acknowledged shootdown instead of the translate path; an
            // ACK drops the pair. A leaf that still translates to THIS
            // frame falls through to the live path: the pending mark
            // was minted by an in-place re-flag, not an unmap, so the
            // sweep unmaps the leaf through the normal phys-match arm
            // (and a failed shootdown there re-marks pending honestly --
            // the PTE really is cleared that time).
            let pending_shootdown = self
                .frame_object(m.frame.id)
                .map(|f| {
                    f.mappings().iter().flatten().any(|fm| {
                        fm.vspace_root == m.vspace_root
                            && fm.user_vaddr == m.user_vaddr
                            && fm.shootdown_pending
                    })
                })
                .unwrap_or(false);
            let mut vmm = crate::mm::vmm::PageTableManager::new_for_process(m.vspace_root);
            let frame_phys = self
                .frame_object(m.frame.id)
                .map(|f| f.phys_base())
                .unwrap_or(PhysAddr::ZERO);
            if pending_shootdown
                && vmm.translate(crate::mm::address::VirtAddr::new(m.user_vaddr))
                    != Some(frame_phys)
            {
                match crate::mm::vmm::PageTableManager::retry_vspace_shootdown(
                    m.vspace_root,
                    crate::mm::address::VirtAddr::new(m.user_vaddr),
                ) {
                    Ok(()) => {
                        self.drop_shared_install_records(sf_id, m);
                        removed += 1;
                    }
                    Err(_) => blocked = true,
                }
                continue;
            }
            match vmm.translate(crate::mm::address::VirtAddr::new(m.user_vaddr)) {
                Some(p) if p == frame_phys => {
                    match vmm.unmap_page(crate::mm::address::VirtAddr::new(m.user_vaddr)) {
                        Ok(_) | Err(crate::mm::vmm::UnmapError::NotMapped) => {
                            self.drop_shared_install_records(sf_id, m);
                            removed += 1;
                        }
                        Err(crate::mm::vmm::UnmapError::ShootdownFailed(..)) => {
                            // R0.1D + F-20-4: PTE cleared, shootdown unproven
                            // -- mark the frame record pending so the next
                            // pass re-drives it; the window stays live.
                            if let Some(frame) = self.frame_object_mut(m.frame.id) {
                                frame.mark_mapping_pending(m.vspace_root, m.user_vaddr);
                            }
                            blocked = true;
                        }
                    }
                },
                _ => {
                    // PTE absent or rebound to a different page: stale
                    // bookkeeping -- drop both records without touching
                    // the tables.
                    self.drop_shared_install_records(sf_id, m);
                    removed += 1;
                }
            }
        }
        if blocked {
            Err(())
        } else {
            Ok(removed)
        }
    }

    /// A-D1-1 helper: drop the paired records one install carried -- the
    /// window-side `SharedInstall` and the frame-side `FrameMapping`
    /// (matched on the full recorded tuple, so a shootdown-pending mark
    /// is rebuilt first when present).
    fn drop_shared_install_records(&mut self, sf_id: u64, m: SharedInstall) {
        let pending = self
            .frame_object(m.frame.id)
            .map(|f| {
                f.mappings().iter().flatten().any(|fm| {
                    fm.vspace_root == m.vspace_root
                        && fm.user_vaddr == m.user_vaddr
                        && fm.shootdown_pending
                })
            })
            .unwrap_or(false);
        if let Some(frame) = self.frame_object_mut(m.frame.id) {
            frame.remove_mapping_exact(FrameMapping {
                vspace_root: m.vspace_root,
                vspace_generation: m.vspace_generation,
                user_vaddr: m.user_vaddr,
                map_flags: m.map_flags,
                mapper_cspace_root: m.mapper_cspace_root,
                shootdown_pending: pending,
            });
        }
        // A-D1-3: a bound-window install's domain-side row releases
        // here -- unmap and destroy both funnel through this drop, so
        // every removal path frees the domain record and its
        // `dma_ref_count`.
        if let Some(dma) = m.dma {
            self.drop_shared_dma_record(dma);
        }
        if let Some(sf) = self.sharedframe_object_mut(sf_id) {
            sf.remove_install_exact(m);
        }
    }

    /// A-D1-3 helper: release the domain-side record one install
    /// planted -- the exact-tuple `DmaMapping` remove plus the
    /// `dma_ref_count` decrement, gated on the recorded domain still
    /// being live. An absent row was already released by
    /// `SYS_DMA_UNMAP` (the domain holder's own authority), and a
    /// dead/recycled domain swept its side at free -- either way the
    /// install's record drops clean with no double-release.
    ///
    /// A-D1-8: a DID-stamped domain may also carry the claim row's
    /// hardware twin -- the SLPT entry a dma-programmed window's
    /// install planted. The claim row is the ledger record the sweep
    /// keys on; when it is present the twin is unmapped too (an absent
    /// twin unmaps no-op). An absent claim row means a domain-side
    /// unmap already released both halves (`dma_domain_unmap`). The
    /// domain's own free is the one exit that leaves twins planted:
    /// `free_dma_domain` drops the cap-side object and its claim rows
    /// only -- the manager domain and its SLPT entries persist dormant
    /// on the dead DID (DIDs are never reissued, so the residue is
    /// unreachable, never live).
    fn drop_shared_dma_record(&mut self, dma: SharedDmaInstall) {
        let (claim_idx, stamped_did) =
            if self.slot_matches_handle(CapType::DmaDomain, dma.domain) {
                self.dma_domain_object_mut(dma.domain.id)
                    .map(|domain| {
                        (
                            domain
                                .mappings
                                .iter()
                                .position(|m| *m == dma.mapping),
                            domain.iommu_domain,
                        )
                    })
                    .unwrap_or((None, None))
            } else {
                (None, None)
            };
        if let Some(idx) = claim_idx {
            // F-DMA-4 (audit-dma-1): the hardware twins drain BEFORE
            // the claim row and its `dma_ref_count` retire -- this
            // drop used to remove the record first and discard both
            // unmaps' results with `let _ =`, so a failed drain left
            // a possibly-live translation beside a dead record and a
            // released retention. A real drain failure now keeps the
            // whole row: the ledger still names the range and the
            // domain holder's own `dma_domain_unmap` (or the next
            // drop pass over a still-live install record) retries
            // the drain. The dry-run refusals absorb like the
            // sibling arm's -- `UnsupportedMapping`/`DomainNotFound`
            // name the absence of hardware work.
            let _ = stamped_did;
            #[cfg(any(test, feature = "iommu"))]
            if let Some(did) = stamped_did {
                let mut drained = true;
                match crate::iommu::unmap_domain_iova(
                    crate::iommu::DmaDomainId(did),
                    crate::iommu::Iova(dma.mapping.iova),
                    dma.mapping.len,
                ) {
                    Ok(_)
                    | Err(crate::iommu::IommuError::UnsupportedMapping)
                    | Err(crate::iommu::IommuError::DomainNotFound) => {}
                    Err(err) => {
                        drained = false;
                        crate::serial_println!(
                            "[CAP] shared dma drop residue: iova drain {:?} at iova={:#x}",
                            err,
                            dma.mapping.iova
                        );
                    }
                }
                // w9-iommu-nested-shadow: the shadowed first-level twin
                // dies in the same drop -- drain-by-record `(gpa, len)`,
                // capability never consulted (a record planted under a
                // nested arm must drain after any coverage re-point).
                match crate::iommu::unmap_domain_fl(
                    crate::iommu::DmaDomainId(did),
                    crate::iommu::Gpa(dma.mapping.iova),
                    dma.mapping.len,
                ) {
                    Ok(_)
                    | Err(crate::iommu::IommuError::UnsupportedMapping)
                    | Err(crate::iommu::IommuError::DomainNotFound) => {}
                    Err(err) => {
                        drained = false;
                        crate::serial_println!(
                            "[CAP] shared dma drop residue: fl drain {:?} at gpa={:#x}",
                            err,
                            dma.mapping.iova
                        );
                    }
                }
                if !drained {
                    return;
                }
            }
            // F-PC-4 (fix-w25-pmm-cdt): dec-then-remove -- release
            // the frame pin before the ledger row retires (the same
            // contract dma_domain_unmap keeps); a missing frame is
            // logged, never silently skipped.
            if let Some(frame) = self.frame_object_mut(dma.mapping.frame_ref) {
                Self::dma_ref_dec(frame, "drop_shared_dma_record");
            } else {
                crate::serial_println!(
                    "[CAP] shared dma drop: frame {} missing -- ref dec skipped",
                    dma.mapping.frame_ref
                );
            }
            if let Some(domain) = self.dma_domain_object_mut(dma.domain.id) {
                domain.mappings.remove(idx);
            }
        }
    }

    /// A-D1-4 helper: rewrite the paired records' `map_flags` after a
    /// re-protected install -- the window-side `SharedInstall` and the
    /// frame-side `FrameMapping` (exact-match like the drop helper: the
    /// shootdown-pending bit is rebuilt first when present so a pending
    /// record can never be mistaken for a clean one). Returns false
    /// when either half misses its exact match -- the pair exists to be
    /// rewritten in lockstep, so a half-update is reported, not
    /// silently committed.
    fn update_shared_install_flags(
        &mut self,
        sf_id: u64,
        m: SharedInstall,
        new_flags: u64,
    ) -> bool {
        let pending = self
            .frame_object(m.frame.id)
            .map(|f| {
                f.mappings().iter().flatten().any(|fm| {
                    fm.vspace_root == m.vspace_root
                        && fm.user_vaddr == m.user_vaddr
                        && fm.shootdown_pending
                })
            })
            .unwrap_or(false);
        let mut hits = true;
        if let Some(frame) = self.frame_object_mut(m.frame.id) {
            hits &= frame.update_mapping_flags(
                FrameMapping {
                    vspace_root: m.vspace_root,
                    vspace_generation: m.vspace_generation,
                    user_vaddr: m.user_vaddr,
                    map_flags: m.map_flags,
                    mapper_cspace_root: m.mapper_cspace_root,
                    shootdown_pending: pending,
                },
                new_flags,
            );
        } else {
            hits = false;
        }
        if let Some(sf) = self.sharedframe_object_mut(sf_id) {
            hits &= sf.update_install_flags(m, new_flags);
        } else {
            hits = false;
        }
        // A-D1-10: the planted domain row mirrors the install's
        // effective rights -- demoting the install narrows the row in
        // lockstep (a demotion that empties the row drops it plus its
        // `dma_ref_count`, the unmap cascade verbatim). The install
        // record is consulted FIRST -- a miss drops `hits` and leaves
        // the domain ledger untouched, never a narrowed row paired
        // with a stale record.
        if let Some(dma) = m.dma {
            let narrowed = if (new_flags & crate::syscall::FRAME_MAP_WRITE) != 0 {
                dma.mapping.perms
            } else {
                dma.mapping.perms & crate::dma_domain::DMA_PERM_READ
            };
            if narrowed != dma.mapping.perms {
                let mut record = m;
                record.map_flags = new_flags;
                let dma_update = (narrowed != 0).then(|| SharedDmaInstall {
                    domain: dma.domain,
                    mapping: crate::dma_domain::DmaMapping {
                        perms: narrowed,
                        ..dma.mapping
                    },
                });
                if let Some(sf) = self.sharedframe_object_mut(sf_id) {
                    hits &= sf.update_install_dma(record, dma_update);
                } else {
                    hits = false;
                }
                if narrowed == 0 {
                    self.drop_shared_dma_record(dma);
                } else if self.slot_matches_handle(CapType::DmaDomain, dma.domain) {
                    if let Some(domain) = self.dma_domain_object_mut(dma.domain.id) {
                        if let Some(row) =
                            domain.mappings.iter_mut().find(|row| **row == dma.mapping)
                        {
                            row.perms = narrowed;
                        }
                    }
                }
            }
        }
        // A-D1-8 (corr): once the paired records committed, the
        // install's THIRD record -- the claim row a bound window
        // planted at map -- narrows to the same word, and the SLPT
        // twin drains + re-plants at the narrowed perms. A demote can
        // never leave the domain ledger or hardware a wider grant
        // than the cap-side records admit.
        if hits {
            self.narrow_shared_dma_claim(sf_id, m, new_flags);
        }
        hits
    }

    /// A-D1-8 helper (corr): propagate a committed demotion to the
    /// install's domain-side record -- the `DmaMapping.perms` claim
    /// row on the bound domain narrows to the install's new word, the
    /// window-side `SharedDmaInstall.mapping` tuple re-keys so the
    /// record still mirrors the ledger row exactly, and the SLPT twin
    /// drains + re-plants at the narrowed perms. An absent row was
    /// released by the domain holder's own `SYS_DMA_UNMAP` -- nothing
    /// to narrow; a dead/recycled domain swept its side at free; an
    /// unprogrammed window or unstamped domain carries no twin to
    /// re-plant. A refused re-plant after drain is fail-closed --
    /// hardware never holds a wider grant than the record.
    /// A-D1-10 (corr): the claim side narrows from the row's own
    /// recorded perms -- the stamped bind ceiling is preserved and the
    /// row never re-widens; a `0` result was already drained (row +
    /// record + twin) by the caller's drop leg, so the helper never
    /// re-plants a removed grant.
    /// F-SD-3 helper (corr-w25-space-doors): restore a restamped claim
    /// row and its install mirror to the word the hardware twin
    /// actually carries. `sharedframe_dma_widen` and
    /// `narrow_shared_dma_claim` restamp the ledger row (and the
    /// install's `SharedDmaInstall` mirror) BEFORE the drain/replant
    /// legs run; a leg that cannot complete calls this so the row and
    /// the mirror restate the OLD word -- record, ledger, and twin
    /// never straddle. `lookup_flags` is the install record's CURRENT
    /// `map_flags` word (`m.map_flags` mid-widen, `new_flags`
    /// mid-narrow, since the caller re-keys the record first) -- the
    /// perms update keys on the tuple the record already carries.
    /// Compiled exactly when at least one hardware leg exists.
    #[cfg(any(feature = "iommu-program", test))]
    fn restore_shared_dma_word(
        &mut self,
        sf_id: u64,
        domain_handle: ObjectHandle,
        install: SharedInstall,
        lookup_flags: u64,
        old_row: crate::dma_domain::DmaMapping,
    ) {
        if let Some(domain) = self.dma_domain_object_mut(domain_handle.id) {
            if let Some(row) = domain.mappings.iter_mut().find(|row| {
                row.iova == old_row.iova
                    && row.len == old_row.len
                    && row.frame_ref == old_row.frame_ref
            }) {
                row.perms = old_row.perms;
            }
        }
        if let Some(sf) = self.sharedframe_object_mut(sf_id) {
            sf.update_install_dma_perms(install, lookup_flags, old_row.perms);
        }
    }

    fn narrow_shared_dma_claim(&mut self, sf_id: u64, m: SharedInstall, new_flags: u64) {
        let Some(dma) = m.dma else { return };
        // The twin mirrors the install's own rights word, not the
        // ceiling-narrowed claim row's -- the trigger is the install's
        // rights actually moving under this commit.
        let mut install_perms = crate::dma_domain::DMA_PERM_READ;
        if (new_flags & crate::syscall::FRAME_MAP_WRITE) != 0 {
            install_perms |= crate::dma_domain::DMA_PERM_WRITE;
        }
        let mut old_install_perms = crate::dma_domain::DMA_PERM_READ;
        if (m.map_flags & crate::syscall::FRAME_MAP_WRITE) != 0 {
            old_install_perms |= crate::dma_domain::DMA_PERM_WRITE;
        }
        if install_perms == old_install_perms {
            return;
        }
        let perms = if (new_flags & crate::syscall::FRAME_MAP_WRITE) != 0 {
            dma.mapping.perms
        } else {
            dma.mapping.perms & crate::dma_domain::DMA_PERM_READ
        };
        if perms == 0 {
            return;
        }
        if !self.slot_matches_handle(CapType::DmaDomain, dma.domain) {
            return;
        }
        if let Some(sf) = self.sharedframe_object_mut(sf_id) {
            sf.update_install_dma_perms(m, new_flags, perms);
        }
        let stamped_did = self
            .dma_domain_object_mut(dma.domain.id)
            .map(|domain| {
                if let Some(row) = domain
                    .mappings
                    .iter_mut()
                    .find(|row| **row == dma.mapping)
                {
                    row.perms = perms;
                }
                domain.iommu_domain
            })
            .unwrap_or(None);
        // The hardware twin drains and re-plants at the narrowed
        // word -- `map_domain_iova`'s in-hold assignment re-check (the
        // m-35-2 stale-stamp guard).
        // A-D1-11: the re-plant runs through the first still-assigned
        // member of the recorded device-set, discriminating the guard
        // the commit leg carries -- `PermissionDenied` (a detached
        // member) tries the next member, every other error fails
        // closed verbatim. Every recorded member failing leaves the
        // row drained (the detached case verbatim).
        let _ = stamped_did;
        // F-SD-3 (corr-w25-space-doors): the claim row and the install
        // mirror restamped to the narrowed word BEFORE the twins moved
        // -- a leg that cannot complete restores the OLD word on both
        // (`restore_shared_dma_word`), and `moved` latches off so a
        // later leg maintains the OLD word (`eff_perms`): record,
        // ledger, and twin never straddle.
        #[allow(unused)]
        let mut moved = true;
        #[cfg(all(feature = "iommu-program", not(test)))]
        if let Some(did) = stamped_did {
            let members = self
                .sharedframe_object(sf_id)
                .map(|sf| sf.dma_programmed_devices())
                .unwrap_or([None; MAX_DMA_PROGRAMMED_DEVICES]);
            if members.iter().any(|member| member.is_some()) {
                let did = crate::iommu::DmaDomainId(did);
                let drained = match crate::iommu::unmap_domain_iova(
                    did,
                    crate::iommu::Iova(dma.mapping.iova),
                    dma.mapping.len,
                ) {
                    Ok(_)
                    | Err(crate::iommu::IommuError::UnsupportedMapping)
                    | Err(crate::iommu::IommuError::DomainNotFound) => true,
                    Err(err) => {
                        crate::serial_println!(
                            "[CAP] dma narrow residue: slpt drain {err:?} at iova={:#x}",
                            dma.mapping.iova
                        );
                        false
                    }
                };
                if !drained {
                    self.restore_shared_dma_word(sf_id, dma.domain, m, new_flags, dma.mapping);
                    moved = false;
                } else {
                    let mut plant_failed = false;
                    if let Some(hpa) = self
                        .frame_object_at(m.frame)
                        .map(|f| f.phys_base().as_u64())
                    {
                        for member in members.iter().flatten() {
                            match crate::iommu::map_domain_iova(
                                unpack_dma_device_bdf(*member),
                                did,
                                crate::iommu::Iova(dma.mapping.iova),
                                crate::iommu::Hpa(hpa),
                                dma.mapping.len,
                                crate::iommu::DmaPerms {
                                    read: true,
                                    write: (perms & crate::dma_domain::DMA_PERM_WRITE) != 0,
                                },
                            ) {
                                Ok(()) => break,
                                Err(crate::iommu::IommuError::PermissionDenied) => continue,
                                Err(err) => {
                                    crate::serial_println!(
                                        "[CAP] dma narrow residue: slpt replant {err:?} at iova={:#x}",
                                        dma.mapping.iova
                                    );
                                    plant_failed = true;
                                    break;
                                }
                            }
                        }
                    }
                    if plant_failed {
                        self.restore_shared_dma_word(
                            sf_id,
                            dma.domain,
                            m,
                            new_flags,
                            dma.mapping,
                        );
                        // Best-effort re-plant the OLD word through
                        // the recorded device-set so the twin agrees
                        // with the restored row.
                        if let Some(hpa) = self
                            .frame_object_at(m.frame)
                            .map(|f| f.phys_base().as_u64())
                        {
                            for member in members.iter().flatten() {
                                match crate::iommu::map_domain_iova(
                                    unpack_dma_device_bdf(*member),
                                    did,
                                    crate::iommu::Iova(dma.mapping.iova),
                                    crate::iommu::Hpa(hpa),
                                    dma.mapping.len,
                                    crate::iommu::DmaPerms {
                                        read: (dma.mapping.perms
                                            & crate::dma_domain::DMA_PERM_READ)
                                            != 0,
                                        write: (dma.mapping.perms
                                            & crate::dma_domain::DMA_PERM_WRITE)
                                            != 0,
                                    },
                                ) {
                                    Ok(()) => break,
                                    Err(crate::iommu::IommuError::PermissionDenied) => continue,
                                    Err(err) => {
                                        crate::serial_println!(
                                            "[CAP] dma narrow residue: slpt restore {err:?} at iova={:#x}",
                                            dma.mapping.iova
                                        );
                                        break;
                                    }
                                }
                            }
                        }
                        moved = false;
                    }
                }
            }
        }
        // w9-iommu-nested-shadow: the shadowed first-level twin narrows
        // in lockstep -- drain-by-record `(gpa, len)` then re-plant at
        // the narrowed word through the first still-assigned member of
        // the recorded device-set (the SL leg's member semantics
        // verbatim, with `gva = user_vaddr` the first-level input).
        // The door-side consult decides: coverage carrying no nested
        // arm has no ledger to maintain, so the leg no-ops -- while a
        // drain still runs whenever a ledger exists (records planted
        // under an earlier capable coverage must retire too).
        #[cfg(any(feature = "iommu-program", test))]
        if let Some(did) = stamped_did {
            let did = crate::iommu::DmaDomainId(did);
            let members = self
                .sharedframe_object(sf_id)
                .map(|sf| sf.dma_programmed_devices())
                .unwrap_or([None; MAX_DMA_PROGRAMMED_DEVICES]);
            if members.iter().any(|member| member.is_some()) {
                // F-SD-3: the narrowed word only while every earlier
                // leg moved; after a failure the FL twin keeps the OLD
                // word so both twins agree with the restored row.
                let eff_perms = if moved { perms } else { dma.mapping.perms };
                let drained = match crate::iommu::unmap_domain_fl(
                    did,
                    crate::iommu::Gpa(dma.mapping.iova),
                    dma.mapping.len,
                ) {
                    Ok(_)
                    | Err(crate::iommu::IommuError::UnsupportedMapping)
                    | Err(crate::iommu::IommuError::DomainNotFound) => true,
                    Err(err) => {
                        crate::serial_println!(
                            "[CAP] dma narrow residue: fl drain {err:?} at gpa={:#x}",
                            dma.mapping.iova
                        );
                        false
                    }
                };
                if !drained {
                    self.restore_shared_dma_word(sf_id, dma.domain, m, new_flags, dma.mapping);
                    moved = false;
                } else if crate::iommu::domain_fl_capable(did) {
                    let mut plant_failed = false;
                    for member in members.iter().flatten() {
                        match crate::iommu::map_domain_fl(
                            unpack_dma_device_bdf(*member),
                            did,
                            crate::iommu::Gva(m.user_vaddr),
                            crate::iommu::Gpa(dma.mapping.iova),
                            dma.mapping.len,
                            crate::iommu::DmaPerms {
                                read: true,
                                write: (eff_perms & crate::dma_domain::DMA_PERM_WRITE) != 0,
                            },
                        ) {
                            Ok(()) => break,
                            Err(crate::iommu::IommuError::PermissionDenied) => continue,
                            Err(err) => {
                                crate::serial_println!(
                                    "[CAP] dma narrow residue: fl replant {err:?} at gpa={:#x}",
                                    dma.mapping.iova
                                );
                                plant_failed = true;
                                break;
                            }
                        }
                    }
                    if plant_failed {
                        self.restore_shared_dma_word(
                            sf_id,
                            dma.domain,
                            m,
                            new_flags,
                            dma.mapping,
                        );
                        moved = false;
                        // Re-plant the OLD word on the FL twin -- and
                        // on the SLPT twin, which may have planted the
                        // narrowed word before this leg refused.
                        if crate::iommu::domain_fl_capable(did) {
                            for member in members.iter().flatten() {
                                match crate::iommu::map_domain_fl(
                                    unpack_dma_device_bdf(*member),
                                    did,
                                    crate::iommu::Gva(m.user_vaddr),
                                    crate::iommu::Gpa(dma.mapping.iova),
                                    dma.mapping.len,
                                    crate::iommu::DmaPerms {
                                        read: (dma.mapping.perms
                                            & crate::dma_domain::DMA_PERM_READ)
                                            != 0,
                                        write: (dma.mapping.perms
                                            & crate::dma_domain::DMA_PERM_WRITE)
                                            != 0,
                                    },
                                ) {
                                    Ok(()) => break,
                                    Err(crate::iommu::IommuError::PermissionDenied) => continue,
                                    Err(err) => {
                                        crate::serial_println!(
                                            "[CAP] dma narrow residue: fl restore {err:?} at gpa={:#x}",
                                            dma.mapping.iova
                                        );
                                        break;
                                    }
                                }
                            }
                        }
                        #[cfg(all(feature = "iommu-program", not(test)))]
                        if let Some(hpa) = self
                            .frame_object_at(m.frame)
                            .map(|f| f.phys_base().as_u64())
                        {
                            for member in members.iter().flatten() {
                                match crate::iommu::map_domain_iova(
                                    unpack_dma_device_bdf(*member),
                                    did,
                                    crate::iommu::Iova(dma.mapping.iova),
                                    crate::iommu::Hpa(hpa),
                                    dma.mapping.len,
                                    crate::iommu::DmaPerms {
                                        read: (dma.mapping.perms
                                            & crate::dma_domain::DMA_PERM_READ)
                                            != 0,
                                        write: (dma.mapping.perms
                                            & crate::dma_domain::DMA_PERM_WRITE)
                                            != 0,
                                    },
                                ) {
                                    Ok(()) => break,
                                    Err(crate::iommu::IommuError::PermissionDenied) => continue,
                                    Err(err) => {
                                        crate::serial_println!(
                                            "[CAP] dma narrow residue: slpt restore {err:?} at iova={:#x}",
                                            dma.mapping.iova
                                        );
                                        break;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// A-D1-1: free a `SharedFrame` object -- sweep every install under
    /// the unmap consult discipline FIRST (never free under a live or
    /// unproven PTE), then clear the slot. `false` retains the object
    /// for the next reclaim pass.
    fn free_sharedframe(&mut self, handle: ObjectHandle, report: &mut DestroyCspaceReport) -> bool {
        if !self.slot_matches_handle(CapType::SharedFrame, handle) {
            return false;
        }
        let obj_id = handle.id;
        if self.sweep_shared_installs(obj_id, None).is_err() {
            return false;
        }
        // A-D1-8: the window's narrowed-bound records die with it --
        // the owner's slot is freed, so its authority bounds go too
        // (entries are keyed generation-exact, so a future window in
        // this slot can never inherit the dead one's demotions).
        for entry in self.shared_narrowed.iter_mut() {
            if entry.is_some_and(|b| b.owner.id == obj_id) {
                *entry = None;
            }
        }
        let Some(slot) = self.shared_frames.get_mut((obj_id - 1) as usize) else {
            return false;
        };
        slot.object = None;
        report.shared_frames_freed += 1;
        if report.events.push((CapType::SharedFrame, obj_id, 5)).is_err() {
            report.events_dropped += 1;
        }
        true
    }

    /// A-30-2 (row 73) `SYS_GMEM_MAP_RANGE` -- bulk guest-RAM map over a
    /// caller-owned *window* CNode: `window_cptr` resolves a CNode whose
    /// `slot_base .. slot_base + page_count` slots hold 4 KiB `Frame`
    /// caps (WRITE + valid CDT, generation-exact object), each passing
    /// the same `SYS_FRAME_MAP` share rule `gmem_map` enforces: a
    /// foreign-owned frame maps only on a `REVOKE`-bearing cap.  The door
    /// commits the maximal contiguous-phys PREFIX run (capped at
    /// `page_count`) -- the one backing interval `Npt::map_range_4k`
    /// programs -- and returns the committed page count; the caller
    /// re-issues at `slot_base += ret` to cover a window a shared
    /// untyped interleaved.
    /// A-D1-9: a head slot holding a 2 MiB / 1 GiB `Frame` cap IS the
    /// whole commit -- one 512- / 262144-page leaf interval through
    /// `map_leaf`; the `page_count` vs window-slots span bound applies
    /// to the 4 KiB arm only.
    /// All checks (cap shape, liveness, gpa
    /// arithmetic, perms, overlap, tracker capacity) precede any backend
    /// write; a mid-map backend failure unwinds the range in
    /// map-reverse order inside `GuestMemoryObject::map_range`.
    /// Success commits ONE interval-compact tracker entry (DQ-30-5(a)).
    pub(crate) fn gmem_map_range(
        &mut self,
        root_cnode: ObjectHandle,
        gmem_cptr: u64,
        window_cptr: u64,
        gpa_base: u64,
        page_count: u64,
        slot_base: u64,
        perms: u8,
    ) -> Result<u64, VmmError> {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(VmmError::CapSpace("CSpace root is dead or recycled"));
        }
        let root_cnode_id = root_cnode.id;
        let gmem_cap = self
            .lookup_slot_cap(root_cnode_id, gmem_cptr)
            .ok_or(VmmError::GmemNotFound)?;
        if gmem_cap.cap_type != CapType::GuestMemory || !gmem_cap.has_right(CapRights::WRITE) {
            return Err(VmmError::CapSpace("guest-memory cap missing WRITE"));
        }
        Self::require_valid_cdt(&gmem_cap)?;

        let window_cap = self
            .lookup_slot_cap(root_cnode_id, window_cptr)
            .ok_or(VmmError::CapSpace("window cnode cap not found"))?;
        if window_cap.cap_type != CapType::CNode || !window_cap.has_right(CapRights::WRITE) {
            return Err(VmmError::CapSpace("window cap is not a writable CNode"));
        }
        Self::require_valid_cdt(&window_cap)?;
        let window = self
            .cnode(window_cap.object_ref)
            .ok_or(VmmError::CapSpace("window cnode object missing"))?;
        let window_slots = window.num_slots() as u64;
        // A-D1-9: the empty/`slot_base` bounds run before the head
        // slot's granularity selects the arm; the `page_count` vs
        // window-slots span bound is a property of the per-4 KiB walk
        // only -- a leaf commit reads exactly the head slot (its covered
        // interior indexes are don't-care under the same page-indexed
        // convention), so a 1 GiB commit's 262144-page span is never
        // bounded by the CNode slot ceiling.
        if page_count == 0 || slot_base >= window_slots {
            return Err(VmmError::InvalidArgument("map window out of cnode bounds"));
        }
        // Arm select: the head slot's granularity is read before the
        // span bound -- a large frame (2 MiB / 1 GiB) IS the whole
        // commit. `head_leaf_pages` is the head frame's size in 4 KiB
        // pages, or 0 when the head slot does not resolve to a live
        // large `Frame` object (a 4 KiB head, a non-Frame head, or an
        // unresolvable head all take the 4 KiB arm and refuse in the
        // walk's own per-slot order).
        let head_leaf_pages = match window
            .get(slot_base as usize)
            .filter(|cap| cap.cap_type == CapType::Frame)
            .and_then(|cap| self.frame_object(cap.object_ref))
            .map(|frame| frame.size_bits())
        {
            Some(crate::syscall::FRAME_OBJECT_SIZE_BITS_2M) => 512,
            Some(crate::syscall::FRAME_OBJECT_SIZE_BITS_1G) => 262_144,
            _ => 0,
        };
        if head_leaf_pages == 0 && page_count > window_slots - slot_base {
            return Err(VmmError::InvalidArgument("map window out of cnode bounds"));
        }

        // Walk the window before touching the gmem object: slots must be
        // live 4 KiB Frame caps whose phys bases form one ascending
        // contiguous run -- one tracker interval is all the door commits
        // (DQ-30-5(a)).  The untyped a domain fills its window from may
        // be shared across domains, so a foreign retype can interleave
        // the run mid-fill; the door therefore commits the maximal
        // contiguous PREFIX run (capped at `page_count`) and returns the
        // committed length -- the caller re-issues the door at
        // `slot_base += ret` to cover the rest, one interval per call.
        //
        // A-D1-9: a head slot holding a 2 MiB / 1 GiB `Frame` cap IS the
        // whole commit -- the leaf arm below runs the walk's per-slot
        // gate battery verbatim on exactly that slot, then commits one
        // `run_pages`-sized leaf interval. A large frame at any non-head
        // position keeps the walk's verbatim refusal.
        let mut hpa_base = 0u64;
        let mut run_pages = 1u64;
        let mut granule_bits = crate::syscall::FRAME_OBJECT_SIZE_BITS_4K;
        if head_leaf_pages != 0 {
            // Leaf arm -- same per-slot gates, evaluated on the head
            // slot only.
            let cap = window
                .get(slot_base as usize)
                .ok_or(VmmError::InvalidMapping("window slot is empty"))?;
            if cap.cap_type != CapType::Frame || !cap.has_right(CapRights::WRITE) {
                return Err(VmmError::CapSpace("window slot is not a writable Frame cap"));
            }
            Self::require_valid_cdt(&cap)?;
            if !self.cap_names_live_object(&cap) {
                return Err(VmmError::InvalidMapping("window frame cap is stale"));
            }
            let frame = self
                .frame_object(cap.object_ref)
                .ok_or(VmmError::InvalidMapping("window frame object missing"))?;
            let leaf_bits = frame.size_bits();
            // The `SYS_FRAME_MAP` share rule, per window slot: a frame
            // owned by another CSpace root maps only when the cap
            // carries `REVOKE`.
            if frame.owner_cspace_root() != root_cnode
                && !cap.has_right(CapRights::REVOKE)
            {
                return Err(VmmError::CapSpace(
                    "frame mapping across CSpace roots requires REVOKE share right",
                ));
            }
            // Leaf-shaped gates, all before any commit: the declared
            // span covers the frame's whole leaf and `gpa_base` is
            // leaf-aligned (hpa alignment is enforced again inside
            // `GuestMemoryObject::map_leaf`, same class as map_iomem).
            if page_count < head_leaf_pages {
                return Err(VmmError::InvalidArgument(
                    "declared page span is smaller than the head frame's leaf",
                ));
            }
            if (gpa_base & ((1u64 << leaf_bits) - 1)) != 0 {
                return Err(VmmError::InvalidGpa);
            }
            hpa_base = frame.phys_base().as_u64();
            run_pages = head_leaf_pages;
            granule_bits = leaf_bits;
        } else {
            for i in 0..page_count {
                let cap = window
                    .get((slot_base + i) as usize)
                    .ok_or(VmmError::InvalidMapping("window slot is empty"))?;
                if cap.cap_type != CapType::Frame || !cap.has_right(CapRights::WRITE) {
                    return Err(VmmError::CapSpace("window slot is not a writable Frame cap"));
                }
                Self::require_valid_cdt(&cap)?;
                if !self.cap_names_live_object(&cap) {
                    return Err(VmmError::InvalidMapping("window frame cap is stale"));
                }
                let frame = self
                    .frame_object(cap.object_ref)
                    .ok_or(VmmError::InvalidMapping("window frame object missing"))?;
                if frame.size_bits() != crate::syscall::FRAME_OBJECT_SIZE_BITS_4K {
                    return Err(VmmError::InvalidMapping("window frame is not 4KiB"));
                }
                // The `SYS_FRAME_MAP` share rule, per window slot: a frame
                // owned by another CSpace root maps only when the cap
                // carries `REVOKE`.
                if frame.owner_cspace_root() != root_cnode
                    && !cap.has_right(CapRights::REVOKE)
                {
                    return Err(VmmError::CapSpace(
                        "frame mapping across CSpace roots requires REVOKE share right",
                    ));
                }
                let hpa = frame.phys_base().as_u64();
                if i == 0 {
                    hpa_base = hpa;
                } else if hpa != hpa_base + i * 4096 {
                    break;
                }
                run_pages = i + 1;
            }
        }

        // F-VMM-1-1: canonical bound at the door -- the committed
        // prefix run's whole gpa span must stay below the guest-phys
        // limit; a base at/above it aliases the low NPT/EPT space.
        vm::gpa_range_within_limit(gpa_base, run_pages * 4096)?;
        let gmem = self
            .gmem_object_mut(gmem_cap.object_ref)
            .ok_or(VmmError::GmemNotFound)?;
        if granule_bits == crate::syscall::FRAME_OBJECT_SIZE_BITS_4K {
            gmem.map_range(gpa_base, PhysAddr::new(hpa_base), run_pages, perms)?;
        } else {
            // A-D1-9: one atomic granule-{21,30} interval -- the
            // tracker's leaf-aware commit installs the PS leaf
            // wholesale (never a 262144-iteration 4 KiB sweep).
            gmem.map_leaf(gpa_base, PhysAddr::new(hpa_base), granule_bits, perms)?;
        }
        Ok(run_pages)
    }

    /// `SYS_GMEM_UNMAP` -- §2.3: remove a 4 KiB guest-physical mapping.
    pub(crate) fn gmem_unmap(
        &mut self,
        root_cnode: ObjectHandle,
        gmem_cptr: u64,
        gpa: u64,
    ) -> Result<(), VmmError> {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(VmmError::CapSpace("CSpace root is dead or recycled"));
        }
        let root_cnode_id = root_cnode.id;
        let gmem_cap = self
            .lookup_slot_cap(root_cnode_id, gmem_cptr)
            .ok_or(VmmError::GmemNotFound)?;
        if gmem_cap.cap_type != CapType::GuestMemory || !gmem_cap.has_right(CapRights::WRITE) {
            return Err(VmmError::CapSpace("guest-memory cap missing WRITE"));
        }
        Self::require_valid_cdt(&gmem_cap)?;

        // F-VMM-1-1: unmap paths bound the caller's gpa identically.
        vm::gpa_within_limit(gpa)?;
        let gmem = self
            .gmem_object_mut(gmem_cap.object_ref)
            .ok_or(VmmError::GmemNotFound)?;
        gmem.unmap_4k(gpa)
    }

    /// `SYS_VM_INJECT_INTERRUPT` -- §2.4: deliver a virtual interrupt to the
    /// `Vm` (applied to each vCPU's backend control state). Requires `WRITE`
    /// on the `Vm` cap.
    pub(crate) fn vm_inject_interrupt(
        &mut self,
        root_cnode: ObjectHandle,
        vm_cptr: u64,
        vector: u8,
    ) -> Result<(), VmmError> {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(VmmError::CapSpace("CSpace root is dead or recycled"));
        }
        let root_cnode_id = root_cnode.id;
        let vm_cap = self
            .lookup_slot_cap(root_cnode_id, vm_cptr)
            .ok_or(VmmError::VmNotFound)?;
        if vm_cap.cap_type != CapType::Vm || !vm_cap.has_right(CapRights::WRITE) {
            return Err(VmmError::CapSpace("vm cap missing WRITE"));
        }
        Self::require_valid_cdt(&vm_cap)?;

        let vm_id = vm_cap.object_ref;

        // F-VMM-1-2: hold EVERY populated vCPU's latch across the whole
        // mutation -- `irq_injection.pending_vector` is Vm-level state a
        // run arm consumes non-atomically (read → arm VMCB → clear)
        // under ITS OWN latch, so writing it while holding only a subset
        // -- or sequentially -- lets a sibling run's `None` clear erase a
        // staged vector (lost injection reported Ok) or lets a VMCB
        // field write land while `vmrun` is in flight on that CPU.
        // Door calls serialize on CAP_SPACE and the run arm only ever
        // holds its own latch, so slot-order acquisition cannot
        // deadlock (no code waits on two vCPU latches at once). A
        // `dying` vCPU is skipped: teardown owns it and no run arm can
        // re-enter it.
        let mut latched: heapless::Vec<
            (*mut vm::VcpuObject, spin::MutexGuard<'_, vm::VcpuLatch>),
            { vm::MAX_VCPUS_PER_VM },
        > = heapless::Vec::new();
        for slot in 0..vm::MAX_VCPUS_PER_VM {
            if let Some(vcpu_id) = self.vm_object(vm_id).and_then(|vm| vm.vcpu_table[slot]) {
                if let Some(vcpu) = self.vcpu_object_mut(vcpu_id) {
                    let vcpu_ptr = vcpu as *mut vm::VcpuObject;
                    // SAFETY: `vcpu_ptr` reborrows the live `vcpu_object_mut` borrow; `addr_of!` names the `latch` field without dereferencing.
                    let latch_ptr = unsafe { core::ptr::addr_of!((*vcpu_ptr).latch) };
                    // SAFETY: `latch_ptr` names the `latch` field of the CAP_SPACE-pinned object; shared reborrow to take its lock.
                    let latch = unsafe { &*latch_ptr }.lock();
                    if !latch.dying {
                        if latched.push((vcpu_ptr, latch)).is_err() {
                            return Err(VmmError::OutOfMemory("vcpu latch set"));
                        }
                    }
                }
            }
        }

        // F-W16NB-REV-1 (corr-w16-nohz-broadcast): a commit must not
        // clobber a latched vector -- a run arm's deferral parks an
        // undeliverable vector in `staged_inject` for as many entries
        // as the block persists, and an unconditional overwrite
        // destroys it after the leg already debited its source (the
        // eat-a-wake class recreated at the commit door). Occupancy is
        // checked under the same latch hold and BEFORE any write, so
        // the commit stays atomic: an occupied slot anywhere refuses
        // the whole door visibly and the caller keeps its source.
        // W17 (inject-starvation): the exception-priority rule also
        // covers the Vm-level latch -- a pending ext-int (>=32)
        // admits an exception-class commit (<32). The commit skips
        // the latch write (the ext-int keeps its place) and stages
        // on the vCPU path; the run arm's `staged.or(pending)`
        // consume then takes the exception first and queues the
        // pending ext-int behind it -- the observed w17 carrier
        // livelock's second half (a LAPIC tick always latched at
        // #UD commit time, refusing every reflect).
        let pending_demotable = self
            .vm_object(vm_id)
            .map(|vm| vm.inject_pending_demotable(vector))
            .unwrap_or(false);
        // F-IRQ-7 (corr-w25-irq-delivery-fixes): the destination a
        // designate-kick (`SYS_VCPU_KICK` on the target vCPU's cptr)
        // recorded in `irq_injection.inject_dest`. The frozen ABI gives
        // this door no destination argument, so the VMM names it
        // out-of-band; `None` keeps the row-56 broadcast exactly. Read
        // BEFORE `inject_interrupt` -- the latch's own consume takes
        // the designation for its `pending_dest` gate.
        let dest = self
            .vm_object(vm_id)
            .and_then(|vm| vm.inject_dest());
        let occupied = self
            .vm_object(vm_id)
            .map(|vm| {
                vm.irq_injection.pending_vector.is_some()
                    && !pending_demotable
            })
            .unwrap_or(false)
            // SAFETY: each `vcpu_ptr` in `latched` names a live slot whose latch this frame holds; field reads under that hold.
            || latched.iter().any(|(vcpu_ptr, _latch)| unsafe {
                // W17 (inject-starvation): exception priority -- an
                // exception-class commit (vector <32) passes a staged
                // ext-int head, which it demotes to the tail inside
                // `inject_interrupt_vcpu`; every other occupancy
                // still refuses visibly (F-W16NB-REV-1).
                vm::VmObject::inject_occupied(&**vcpu_ptr)
                    && !vm::VmObject::inject_demotable(&**vcpu_ptr, vector)
            });
        if occupied {
            return Err(VmmError::InjectOccupied);
        }

        if !pending_demotable {
            self.vm_object_mut(vm_id)
                .ok_or(VmmError::VmNotFound)?
                .inject_interrupt(vector)?;
        }

        // corr-deep-audit-2 (F-DA-4): a committed vector <32 that at
        // least one live vCPU reported is a synchronous reflection --
        // it belongs to the faulting context, not to every latched
        // vCPU. Stage it on each reporter (each still draws its own
        // error code inside `inject_interrupt_vcpu`); a sibling that
        // never faulted keeps its own instruction stream instead of
        // receiving a code-free copy of the fault. A <32 commit no
        // vCPU reported -- a host-driven NMI/exception -- keeps the
        // external broadcast policy, and every >=32 commit is a
        // broadcast by definition. The shared latch still shadows the
        // commit for occupancy; the run arms keep it off siblings
        // that carry no staged copy.
        let reflection_targeted = vector < 32
            // SAFETY: each `vcpu_ptr` in `latched` names a live slot whose latch this frame holds; `reported_exception` reads under that hold.
            && latched.iter().any(|(vcpu_ptr, _latch)| unsafe {
                matches!(
                    (**vcpu_ptr).reported_exception,
                    Some((reported, _)) if reported == vector
                )
            });
        for (vcpu_ptr, _latch) in latched.iter_mut() {
            // SAFETY: `vcpu_ptr` names a live slot whose latch this frame holds; exclusive reborrow for the delivery surface.
            let vcpu = unsafe { &mut **vcpu_ptr };
            if reflection_targeted
                && !matches!(
                    vcpu.reported_exception,
                    Some((reported, _)) if reported == vector
                )
            {
                continue;
            }
            // F-IRQ-7 (corr-w25-irq-delivery-fixes): a designated >=32
            // commit stages on the destination vCPU alone -- the RTE's
            // physical destination cannot leak to a sibling through the
            // broadcast. Undesignated commits keep every latched vCPU.
            if vector >= 32 && matches!(dest, Some(d) if d != vcpu.table_slot) {
                continue;
            }
            vm::VmObject::inject_interrupt_vcpu(vcpu, vector)?;
        }
        Ok(())
    }

    /// `SYS_VM_RESET` -- W19 (vm-reset-op): the VM-wide reset
    /// transaction that closes F-DA-6 (RESET-EPOCH-PROOF.md, option
    /// A). Atomically discards every prior-epoch delivery occupant
    /// and advances `boot_generation`; the VMM commits its model
    /// rebuild + `author_vcpu_entry` only after this op succeeds.
    ///
    /// Contract:
    ///   1. WRITE on the Vm cap + valid CDT (same door gate as
    ///      `vm_inject_interrupt`).
    ///   2. Every populated vCPU must be safely parked -- `Entered`,
    ///      `dying`, `kick_pending` (kicked into entry), or bound to
    ///      a runner's `active_vcpu` in the prepare -> run window
    ///      (the "armed entry-fail relatch local") refuses the whole
    ///      op `VmBusy` BEFORE any mutation. `active_vcpu` is
    ///      scanned BEFORE the latch like `park_preflight`: the
    ///      runner dropped CAP_SPACE at prepare-return and cannot
    ///      bind a new marker once every latch is held.
    ///   3. Lock order: `CAP_SPACE -> vCPU latch (vcpu_table slot
    ///      order) -> VMX_RUN_GATE`. Doors serialize on CAP_SPACE
    ///      and the run arm holds only its own latch, so multi-latch
    ///      acquisition cannot deadlock; the VMX clear is downstream
    ///      of the held latches -- the run arm's own
    ///      `vcpu.latch -> VMX_RUN_GATE` direction verbatim.
    ///   4. `boot_generation` advances by `checked_add(1)` inside
    ///      the clear slice, before any mutation -- exhaustion
    ///      refuses `VmGenerationExhausted`, no mutation.
    ///   5. Cleared atomically: `irq_injection.pending_vector` +
    ///      per-vCPU staged head/code/tail/age, reported exception
    ///      and #PF qualification, `last_exit_hlt`; then the backend
    ///      entry-event/window surface (VMX 0x4016/0x4018 + 0x4002
    ///      bit 2, SVM `int_vector`/`V_IRQ`). Every structural write
    ///      after the guard window is infallible -- all-or-nothing
    ///      by construction. A backend clear failure is census-
    ///      visible, never fatal: the run arm rewrites all three
    ///      entry fields unconditionally at the next entry, so any
    ///      residue is provably dead.
    ///   6. Per-surface discard census printed; the new generation
    ///      returned (RAX=0, RDX=generation).
    pub(crate) fn vm_reset(
        &mut self,
        root_cnode: ObjectHandle,
        vm_cptr: u64,
    ) -> Result<u64, VmmError> {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(VmmError::CapSpace("CSpace root is dead or recycled"));
        }
        let root_cnode_id = root_cnode.id;
        let vm_cap = self
            .lookup_slot_cap(root_cnode_id, vm_cptr)
            .ok_or(VmmError::VmNotFound)?;
        if vm_cap.cap_type != CapType::Vm || !vm_cap.has_right(CapRights::WRITE) {
            return Err(VmmError::CapSpace("vm cap missing WRITE"));
        }
        Self::require_valid_cdt(&vm_cap)?;

        let vm_id = vm_cap.object_ref;

        // Clause 2/3: the all-parked guard, then every latch in slot
        // order for the whole transaction.
        let mut latched: heapless::Vec<
            (*mut vm::VcpuObject, spin::MutexGuard<'_, vm::VcpuLatch>),
            { vm::MAX_VCPUS_PER_VM },
        > = heapless::Vec::new();
        let mut vcpu_ptrs: heapless::Vec<*mut vm::VcpuObject, { vm::MAX_VCPUS_PER_VM }> =
            heapless::Vec::new();
        for slot in 0..vm::MAX_VCPUS_PER_VM {
            if let Some(vcpu_id) = self.vm_object(vm_id).and_then(|vm| vm.vcpu_table[slot]) {
                if self.any_thread_active_vcpu_is(vcpu_id) {
                    return Err(VmmError::VmBusy);
                }
                if let Some(vcpu) = self.vcpu_object_mut(vcpu_id) {
                    // Lock order: `CAP_SPACE` -> vCPU latch.  Take the
                    // raw object pointer first, then lock the latch via
                    // that pointer so the vCPU object is not borrowed
                    // both ways at once (mirror of vcpu_pause).
                    let vcpu_ptr = vcpu as *mut vm::VcpuObject;
                    // SAFETY: `vcpu_ptr` reborrows the live `vcpu_object_mut` borrow; `addr_of!` names the `latch` field without dereferencing.
                    let latch_ptr = unsafe { core::ptr::addr_of!((*vcpu_ptr).latch) };
                    // SAFETY: `latch_ptr` names the `latch` field of the CAP_SPACE-pinned object; shared reborrow to take its lock.
                    let latch = unsafe { &*latch_ptr }.lock();
                    if latch.dying || !matches!(latch.run_state, vm::VcpuRunState::Parked) {
                        return Err(VmmError::VmBusy);
                    }
                    // The slot's latch is held by this frame, so no
                    // other writer races the kick flag read.
                    // SAFETY: `vcpu_ptr` names the latched live slot; atomic kick read under the held latch.
                    if unsafe { &*vcpu_ptr }
                        .kick_pending
                        .load(core::sync::atomic::Ordering::Acquire)
                    {
                        return Err(VmmError::VmBusy);
                    }
                    if latched.push((vcpu_ptr, latch)).is_err() || vcpu_ptrs.push(vcpu_ptr).is_err()
                    {
                        return Err(VmmError::OutOfMemory("vcpu latch set"));
                    }
                }
            }
        }

        // Clauses 4/5: the extracted transaction core -- the
        // generation check runs inside, before the first mutation.
        let (generation, mut census) = self
            .vm_object_mut(vm_id)
            .ok_or(VmmError::VmNotFound)?
            .reset_delivery_epoch(&mut vcpu_ptrs)?;

        // Clause 5 (backend surface): eager clear under the held
        // latches; failures are census-visible, never fatal -- the
        // next entry rewrites every entry surface unconditionally.
        for (vcpu_ptr, _latch) in latched.iter_mut() {
            // Each pointer names a distinct live slot whose latch this
            // frame holds -- exclusive for the borrow's duration.
            // SAFETY: each `vcpu_ptr` in `latched` names a distinct live slot whose latch this frame holds; exclusive for the borrow's duration.
            let vcpu = unsafe { &mut **vcpu_ptr };
            match &mut vcpu.backend_state {
                #[cfg(feature = "hypervisor-vmx")]
                vm::VcpuBackendState::Vmx { vmcs, .. } => {
                    match crate::arch::x86_64::vmxrun::reset_entry_surface(vmcs) {
                        Ok(armed) => census.backend_surfaces += armed as u32,
                        Err(err) => {
                            census.backend_errors += 1;
                            crate::serial_println!(
                                "[VM] SYS_VM_RESET backend clear failed: {}",
                                err.as_str()
                            );
                        }
                    }
                }
                #[cfg(feature = "hypervisor-svm")]
                vm::VcpuBackendState::Svm { vmcb, .. } => {
                    if vmcb
                        .read_int_control()
                        .map(|ctl| ctl & (1u32 << 8) != 0)
                        .unwrap_or(false)
                    {
                        census.backend_surfaces += 1;
                    }
                    if vmcb.set_int_vector(0).is_err() || vmcb.set_int_control(0).is_err() {
                        census.backend_errors += 1;
                    }
                }
                _ => {}
            }
        }

        // Clause 6: per-surface census + the committed generation.
        crate::serial_println!(
            "[VM] SYS_VM_RESET gen={} total={} pend={} head={} code={} tail={} age={} exc={} pfq={} hlt={} backend={} berr={}",
            generation,
            census.pending_vector
                + census.staged_head
                + census.staged_code
                + census.tail_elems
                + census.aged_heads
                + census.exceptions
                + census.pf_quals
                + census.hlt_marks
                + census.backend_surfaces,
            census.pending_vector,
            census.staged_head,
            census.staged_code,
            census.tail_elems,
            census.aged_heads,
            census.exceptions,
            census.pf_quals,
            census.hlt_marks,
            census.backend_surfaces,
            census.backend_errors,
        );
        Ok(generation)
    }

    /// Row 94. Lock order: CAP_SPACE -> target latch. No sibling latch
    /// or VM pending cell is written. SIPI-release follows entry authoring.
    pub(crate) fn vm_vcpu_init(
        &mut self,
        root_cnode: ObjectHandle,
        vm_cptr: u64,
        target: u64,
        phase: u64,
    ) -> Result<(), VmmError> {
        static REQUESTS: AtomicU64 = AtomicU64::new(0);
        static INITS: AtomicU64 = AtomicU64::new(0);
        static SIPIS: AtomicU64 = AtomicU64::new(0);
        static BUSY: AtomicU64 = AtomicU64::new(0);
        static BSP: AtomicU64 = AtomicU64::new(0);
        static REFUSED: AtomicU64 = AtomicU64::new(0);
        REQUESTS.fetch_add(1, Ordering::Relaxed);
        let mut census = vm::VmResetCensus::default();
        let result = (|| {
            if !self.slot_matches_handle(CapType::CNode, root_cnode) {
                return Err(VmmError::CapSpace("CSpace root is dead or recycled"));
            }
            let cap = self
                .lookup_slot_cap(root_cnode.id, vm_cptr)
                .ok_or(VmmError::VmNotFound)?;
            if cap.cap_type != CapType::Vm || !cap.has_right(CapRights::WRITE) {
                return Err(VmmError::CapSpace("vm cap missing WRITE"));
            }
            Self::require_valid_cdt(&cap)?;
            if target == 0 {
                BSP.fetch_add(1, Ordering::Relaxed);
                return Err(VmmError::InvalidArgument("BSP INIT requires VM reset"));
            }
            if target >= vm::MAX_VCPUS_PER_VM as u64 || phase > 1 {
                return Err(VmmError::InvalidArgument("INIT selector or phase"));
            }
            let id = self
                .vm_object(cap.object_ref)
                .ok_or(VmmError::VmNotFound)?
                .vcpu_table[target as usize]
                .ok_or(VmmError::VcpuNotFound)?;
            if self.any_thread_active_vcpu_is(id) {
                BUSY.fetch_add(1, Ordering::Relaxed);
                return Err(VmmError::VmBusy);
            }
            #[cfg(feature = "guest-apic-bus")]
            let apic_vm = self.vm_object_mut(cap.object_ref).ok_or(VmmError::VmNotFound)?
                as *mut vm::VmObject;
            let vcpu = self.vcpu_object_mut(id).ok_or(VmmError::VcpuNotFound)?;
            let vcpu_ptr = vcpu as *mut vm::VcpuObject;
            // SAFETY: `vcpu_ptr` reborrows the live `vcpu_object_mut` borrow; `addr_of!` names the `latch` field without dereferencing.
            let latch_ptr = unsafe { core::ptr::addr_of!((*vcpu_ptr).latch) };
            // SAFETY: `latch_ptr` names the `latch` field of the CAP_SPACE-pinned object; shared reborrow to take its lock.
            let latch = unsafe { &*latch_ptr }.lock();
            if latch.dying
                || !matches!(latch.run_state, vm::VcpuRunState::Parked)
                // SAFETY: `vcpu_ptr` names the latched live slot; atomic kick read under the held latch.
                || unsafe { (*vcpu_ptr).kick_pending.load(Ordering::Acquire) }
            {
                BUSY.fetch_add(1, Ordering::Relaxed);
                return Err(VmmError::VmBusy);
            }
            // SAFETY: `vcpu_ptr` names the latched live slot; exclusive reborrow while its latch is held.
            let vcpu = unsafe { &mut *vcpu_ptr };
            if phase == 0 {
                census = vm::VmObject::init_vcpu_delivery(vcpu);
                INITS.fetch_add(1, Ordering::Relaxed);
            } else {
                if !vcpu.wait_sipi {
                    return Err(VmmError::InvalidArgument("SIPI target not waiting"));
                }
                vcpu.wait_sipi = false;
                SIPIS.fetch_add(1, Ordering::Relaxed);
            }
            #[cfg(feature = "guest-apic-bus")]
            {
                // Target latch stays held across both delivery-domain clears.
                // SAFETY: `apic_vm` names the CAP_SPACE-pinned `VmObject`; shared reborrow locks the bus while the target latch stays held.
                let mut bus = unsafe { &(*apic_vm).guest_apic }.lock();
                if phase == 0 { bus.reset_target(target as usize); }
                else { bus.release_target(target as usize); }
            }
            Ok(())
        })();
        if result.is_err() {
            REFUSED.fetch_add(1, Ordering::Relaxed);
        }
        crate::serial_println!(
            "[VM] SYS_VM_VCPU_INIT target={} phase={} req={} init={} sipi={} busy={} bsp={} refused={} ok={} head={} code={} tail={} age={} exc={} pfq={} hlt={} wait={}",
            target, phase, REQUESTS.load(Ordering::Relaxed), INITS.load(Ordering::Relaxed),
            SIPIS.load(Ordering::Relaxed), BUSY.load(Ordering::Relaxed), BSP.load(Ordering::Relaxed),
            REFUSED.load(Ordering::Relaxed), u8::from(result.is_ok()), census.staged_head,
            census.staged_code, census.tail_elems, census.aged_heads, census.exceptions,
            census.pf_quals, census.hlt_marks, u8::from(result.is_ok() && phase == 0)
        );
        result
    }

    /// `SYS_VM_SET_MSR_INTERCEPT` -- §2.1: configure MSR interception.
    pub(crate) fn vm_set_msr_intercept(
        &mut self,
        root_cnode: ObjectHandle,
        vm_cptr: u64,
        msr: u32,
        flags: u8,
    ) -> Result<(), VmmError> {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(VmmError::CapSpace("CSpace root is dead or recycled"));
        }
        let root_cnode_id = root_cnode.id;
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

    /// `SYS_VM_SET_IO_INTERCEPT` -- §2.1: configure I/O port interception.
    pub(crate) fn vm_set_io_intercept(
        &mut self,
        root_cnode: ObjectHandle,
        vm_cptr: u64,
        port: u16,
        flags: u8,
    ) -> Result<(), VmmError> {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(VmmError::CapSpace("CSpace root is dead or recycled"));
        }
        let root_cnode_id = root_cnode.id;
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

    /// §9.4 `SYS_VCPU_RUN` -- resolve the `Vcpu` cap and return stable
    /// object pointers.  `CAP_SPACE` remains held by the caller; the caller
    /// must drop it before invoking `VcpuObject::run`.
    pub(crate) fn vcpu_run_prepare(
        &mut self,
        root_cnode: ObjectHandle,
        vcpu_cptr: u64,
        active: &mut vm::ActiveVcpuGuard,
    ) -> Result<vm::VcpuRunContext, VmmError> {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(VmmError::CapSpace("CSpace root is dead or recycled"));
        }
        let root_cnode_id = root_cnode.id;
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

    /// `SYS_VCPU_PAUSE` -- §9.4: set the vCPU pause marker and, for SVM,
    /// arm the HLT intercept.  Requires `WRITE` on the `Vcpu` cap.
    pub(crate) fn vcpu_pause(
        &mut self,
        root_cnode: ObjectHandle,
        vcpu_cptr: u64,
    ) -> Result<(), VmmError> {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(VmmError::CapSpace("CSpace root is dead or recycled"));
        }
        let root_cnode_id = root_cnode.id;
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
        // SAFETY: `vcpu_ptr` reborrows the live `vcpu_object_mut` borrow; `addr_of!` names the `latch` field without dereferencing.
        let latch_ptr = unsafe { core::ptr::addr_of!((*vcpu_ptr).latch) };
        // SAFETY: `latch_ptr` names the `latch` field of the CAP_SPACE-pinned object; shared reborrow to take its lock.
        let latch = unsafe { &*latch_ptr }.lock();
        if latch.dying {
            return Err(VmmError::VcpuDying);
        }
        // SAFETY: callee contract -- the door holds the vCPU object latch acquired just above.
        unsafe { vm::VcpuObject::pause(vcpu_ptr) }
    }

    /// `SYS_VCPU_KICK` (A-36-1, row 76) -- the async vCPU interrupt door.
    /// Same owner-gate shape as `vcpu_pause`: `Vcpu` + `WRITE` + valid
    /// CDT. On a resident vCPU (`Entered`) it posts the kick IPI via the
    /// atomic resident mirror; on a parked one the flag is consumed at
    /// the next run entry (DQ-36-1(a)). Coalesced -- a second kick on a
    /// latched flag returns `Ok` (P36-R2).
    ///
    /// The door never spins on the vCPU latch -- `VcpuObject::run` holds
    /// it for the whole in-flight `vmrun`, so a latch take could never
    /// observe `Entered` anyway; `VcpuObject::kick` `try_lock`s only to
    /// read the dying bit.
    pub(crate) fn vcpu_kick(
        &mut self,
        root_cnode: ObjectHandle,
        vcpu_cptr: u64,
    ) -> Result<(), VmmError> {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(VmmError::CapSpace("CSpace root is dead or recycled"));
        }
        let root_cnode_id = root_cnode.id;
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
        // F-IRQ-7 (corr-w25-irq-delivery-fixes): the kick doubles as
        // the row-56 door's destination-designation channel -- the
        // only vCPU-addressed event door in the frozen ABI names the
        // destination the next `vm_inject_interrupt` commit stages
        // on. Last-write-wins: the leg re-designates before every
        // commit.
        let vm_id = vcpu.vm_id;
        let table_slot = vcpu.table_slot;
        // SAFETY: callee contract -- `vcpu` is the cap-resolved live object (WRITE right checked above); `kick` needs the pinned pointer.
        unsafe { vm::VcpuObject::kick(vcpu)? };
        if let Some(vm) = self.vm_object_mut(vm_id) {
            vm.irq_injection
                .inject_dest
                .store(table_slot as u8, Ordering::Release);
        }
        Ok(())
    }

    /// A-29-1 (row 71) `SYS_VCPU_REGS` -- the register door over a parked
    /// vCPU's kernel-held image (`SvmExitFrame` GPRs + VMCB
    /// `RSP`/`RIP`/`RFLAGS`/`NRIP`; see `vm::VcpuObject::regs`).  Scalars
    /// only (P30-R4 / DQ-30-2): `op` is `VCPU_REGS_OP_*`, `reg_id` is
    /// `VCPU_REG_*` (ignored by `SET_RIP`/`READ_NRIP`), `value` feeds
    /// `WRITE`/`SET_RIP`; the returned u64 carries the read value.
    ///
    /// The door takes the vCPU latch for the whole op -- a dying or
    /// in-flight (`Entered`) vCPU owns its register file, so the door
    /// refuses it typed-invalid rather than racing an entry.  Door ops
    /// never touch §9.5 currency records (`last_cpu`/`cpu_history`).
    pub(crate) fn vcpu_regs(
        &mut self,
        root_cnode: ObjectHandle,
        vcpu_cptr: u64,
        op: u64,
        reg_id: u64,
        value: u64,
    ) -> Result<u64, VmmError> {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(VmmError::CapSpace("CSpace root is dead or recycled"));
        }
        let root_cnode_id = root_cnode.id;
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
        // Lock order: `CAP_SPACE` → vCPU latch (mirror of vcpu_pause).
        let vcpu_ptr = vcpu as *mut VcpuObject;
        // SAFETY: `vcpu_ptr` reborrows the live `vcpu_object_mut` borrow; `addr_of!` names the `latch` field without dereferencing.
        let latch_ptr = unsafe { core::ptr::addr_of!((*vcpu_ptr).latch) };
        // SAFETY: `latch_ptr` names the `latch` field of the CAP_SPACE-pinned object; shared reborrow to take its lock.
        let latch = unsafe { &*latch_ptr }.lock();
        if latch.dying {
            return Err(VmmError::VcpuDying);
        }
        if latch.run_state != vm::VcpuRunState::Parked {
            return Err(VmmError::VcpuNotParked);
        }
        // SAFETY: callee contract -- the door holds the vCPU object latch and verified `Parked` above.
        unsafe { vm::VcpuObject::regs(vcpu_ptr, op, reg_id, value) }
    }

    /// A-30-1 (row 72) `SYS_VCPU_SREGS` -- the segment door over a parked
    /// vCPU's guest-state image (`VcpuSregImage` on ModelOnly/`Vmcs`,
    /// the VMCB save area on SVM; see `vm::VcpuObject::sregs`). Same
    /// scalar map and refusal band as `vcpu_regs`: `op` is
    /// `VCPU_SREGS_OP_*`, `sreg_id` is `VCPU_SREG_*`, `value` feeds
    /// `WRITE`; the returned u64 carries the read value. The door takes
    /// the vCPU latch for the whole op -- a dying or in-flight
    /// (`Entered`) vCPU owns its segment state, so the door refuses it
    /// typed-invalid rather than racing an entry. Door ops never touch
    /// §9.5 currency records (`last_cpu`/`cpu_history`).
    pub(crate) fn vcpu_sregs(
        &mut self,
        root_cnode: ObjectHandle,
        vcpu_cptr: u64,
        op: u64,
        sreg_id: u64,
        value: u64,
    ) -> Result<u64, VmmError> {
        if !self.slot_matches_handle(CapType::CNode, root_cnode) {
            return Err(VmmError::CapSpace("CSpace root is dead or recycled"));
        }
        let root_cnode_id = root_cnode.id;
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
        // Lock order: `CAP_SPACE` → vCPU latch (mirror of vcpu_pause).
        let vcpu_ptr = vcpu as *mut VcpuObject;
        // SAFETY: `vcpu_ptr` reborrows the live `vcpu_object_mut` borrow; `addr_of!` names the `latch` field without dereferencing.
        let latch_ptr = unsafe { core::ptr::addr_of!((*vcpu_ptr).latch) };
        // SAFETY: `latch_ptr` names the `latch` field of the CAP_SPACE-pinned object; shared reborrow to take its lock.
        let latch = unsafe { &*latch_ptr }.lock();
        if latch.dying {
            return Err(VmmError::VcpuDying);
        }
        if latch.run_state != vm::VcpuRunState::Parked {
            return Err(VmmError::VcpuNotParked);
        }
        // SAFETY: callee contract -- the door holds the vCPU object latch and verified `Parked` above.
        unsafe { vm::VcpuObject::sregs(vcpu_ptr, op, sreg_id, value) }
    }

    /// MOVE a cap between slots. `Ok(moved_ioport)` reports whether the
    /// cap that actually moved was IoPort-typed -- derived inside this
    /// hold from the cap that was removed, so the caller's sweep
    /// decision can never race a same-slot mutation (a-class-rrc-rev-corr,
    /// R-CLASS-RRC-REV-1-3).
    pub(crate) fn move_cap_between_slots(
        &mut self,
        root_cnode_id: u64,
        source_cptr: u64,
        dest_cnode_cptr: u64,
        dest_slot: usize,
    ) -> Result<bool, &'static str> {
        // F-CL-4: the source resolves through the full cptr walk, the
        // same path COPY/MINT/RETYPE take -- a cap parked inside a child
        // CNode is a legal MOVE source (the flat `usize` decode only
        // ever reached top-level slots). `lookup_slot_cap_coords`
        // applies the same live-object + live-edge gates the F-CNODE-1-9
        // check enforced inline: MOVE never transports a corpse.
        let (source_cnode_id, source_slot, source_cap) = self
            .lookup_slot_cap_coords(root_cnode_id, source_cptr, true)
            .ok_or("invalid source cptr")?;
        if source_cap.cap_type == CapType::Null {
            return Err("source capability is null");
        }
        // R0.8 §6: `Authority` is unconditionally non-delegable --
        // MOVE does not consult GRANT, so the type check is explicit.
        if source_cap.cap_type == CapType::Authority {
            return Err("Authority capabilities are not delegable");
        }

        let dest_cnode_cap = self.resolve_dest_cnode(root_cnode_id, dest_cnode_cptr)?;
        // R0.8 §1.4: MOVE is a delegation channel under the identical
        // rule -- a bound cap moves only inside its OwningRoot's CSpace.
        // The cap keeps its CDT identity, so the binding moves with it.
        self.delegation_binding_gate(&source_cap, root_cnode_id, &dest_cnode_cap)?;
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

        let dest_cnode = self
            .cnode_mut(dest_cnode_id)
            .ok_or("invalid destination CNode object")?;
        // F-CS-2: the fallible insert commits before the destructive
        // remove -- a refused insert leaves the source slot untouched
        // instead of dropping a live cap. (The dest pre-checks above
        // make this Err arm unreachable today; the ordering hardens
        // against any gate landing between the checks and the write.)
        // Funnel parity (F-CAP-1-12): the moved cap passed
        // `insert_cap_slot` on its original install and keeps its CDT
        // edge + generation verbatim -- EXECUTE ban, Authority mask, gen
        // stamp, and rooted edge all still hold.
        let cap = source_cap.clone();
        let replaced = dest_cnode.insert(dest_slot, cap)?;
        debug_assert!(replaced.is_none());
        // The source slot was verified occupied inside this same hold
        // and the insert only wrote the pre-checked empty dest slot, so
        // the remove cannot fail here; the fallback keeps the verdict
        // derived from the cap that actually moved.
        let moved = self
            .cnode_mut(source_cnode_id)
            .and_then(|cn| cn.remove(source_slot));
        debug_assert!(moved.is_some());
        let moved_ioport = moved.unwrap_or(source_cap).cap_type == CapType::IoPort;
        Ok(moved_ioport)
    }

    /// Compute the first four (start, end) I/O port ranges encoded in all
    /// IoPort capabilities present in the given CNode's top-level slots.
    /// Recorded bound (F-CAP-1-7): the scan does not recurse -- an IoPort
    /// cap nested inside a deeper CNode is invisible to
    /// `recompute_ioport_ranges`; fail-closed for range loss, bounded
    /// stale until the next recompute. Used to rebuild a thread's
    /// `allowed_io_ranges` after an IoPort cap is revoked. `None`
    /// marks a vacant slot -- a (0, 0) range is a real port-0-only
    /// grant, not vacancy (a-sys-corr, F-SYS-1-5).
    ///
    /// a-class-rrc-rev-c-corr (R-CLASS-RRC-REV-C-5): past
    /// `MAX_IO_RANGES` IoPort caps the derivation truncates
    /// DETERMINISTICALLY -- slots are scanned in increasing index order
    /// and the first `MAX_IO_RANGES` IoPort caps win; excess caps are
    /// dropped identically on every sweep, so the truncated answer is
    /// stable, never input-order dependent. The enable door refuses
    /// explicitly (`u64::MAX`) once a thread's `allowed_io_ranges` is
    /// full -- a grant is never silently dropped on the install path.
    pub(crate) fn ioport_ranges_for_root(
        &self,
        root_cnode_id: u64,
    ) -> [Option<(u16, u16)>; crate::sched::tcb::MAX_IO_RANGES] {
        let mut ranges = [None; crate::sched::tcb::MAX_IO_RANGES];
        // F-CL-1: a cap counts only while its delegation is alive -- the
        // same liveness oracle `object_referenced` applies (live object
        // AND a valid CDT edge, edge checked under one `CDT.lock()` for
        // the whole scan). A dead-edge zombie cap grants nothing: until
        // now every `recompute_ioport_ranges` re-derived `allowed_io_ranges`
        // from it verbatim, so a killed delegation's grant stayed sticky.
        let cdt = CDT.lock();
        if let Some(cnode) = self.cnode(root_cnode_id) {
            for slot_idx in 0..cnode.num_slots() {
                if let Some(cap) = cnode.get(slot_idx) {
                    if cap.cap_type == CapType::IoPort
                        && self.cap_names_live_object(&cap)
                        && Self::cap_edge_valid_with(&cap, &cdt)
                    {
                        let start = (cap.object_ref & 0xFFFF) as u16;
                        let end = ((cap.object_ref >> 16) & 0xFFFF) as u16;
                        for i in 0..crate::sched::tcb::MAX_IO_RANGES {
                            if ranges[i].is_none() {
                                ranges[i] = Some((start, end));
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
    /// feeding A-19-5 (`SYS_ERR_RECLAIM_RETAINED`) -- success-with-
    /// information, the authority is gone either way.
    pub(crate) fn revoke_cap_in_slot(
        &mut self,
        root_cnode_id: u64,
        target_cptr: u64,
    ) -> Result<(bool, usize), &'static str> {
        // F-CL-4: the target resolves through the full cptr walk -- a
        // delegated subtree anchored inside a child CNode is revocable
        // here, not only top-level slots. The resolver's live-object arm
        // is off (`require_live_object = false`): revocation is the
        // cleanup path for a cap whose edge still lives whatever its
        // object became, matching the old flat-index read exactly. The
        // sweep below already removes the dead-edge cap wherever the
        // resolved slot lives, nested or top-level.
        let (_, _, cap) = self
            .lookup_slot_cap_coords(root_cnode_id, target_cptr, false)
            .ok_or("invalid target cptr")?;
        let (cdt_node, cdt_gen) = {
            if cap.cdt_node == CDT_NODE_NONE {
                return Err("target capability has no CDT node");
            }
            (cap.cdt_node, cap.cdt_gen)
        };

        // One guard across revoke AND the sweep: revoke frees node ids onto
        // the CDT free list immediately, so a lock gap here would let a
        // concurrent derive() reallocate a just-freed id and make a stale
        // capability's is_valid() true again -- it would survive the sweep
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
        cdt.revoke(cdt_node);

        // R-19-3 §3.3: the sweep collects every cap it removes as a reclaim
        // candidate, bounded at 256. Overflow truncates and NEVER fails the
        // revoke -- the orphan sweep (§3.7) collects the remainder; a
        // bookkeeping vector must not veto authority removal.
        let mut removed_ioport = false;
        let mut omitted = 0usize;
        let mut candidates: heapless::Vec<(CapType, ObjectHandle), 256> = heapless::Vec::new();
        // R0.8 §4 / Phase 24.5c: the claims this sweep touches -- every
        // (device, generation) that lost a bound cap -- and the subset
        // whose `BROKER_FACING` anchor died (claim death). Deduped;
        // bounded by the binding table's capacity.
        let mut released: heapless::Vec<(DeviceId, u32), { ownership::MAX_DEVICE_BINDINGS }> =
            heapless::Vec::new();
        let mut anchor_dead: heapless::Vec<(DeviceId, u32), { ownership::MAX_DEVICE_BINDINGS }> =
            heapless::Vec::new();
        for cnode_slot in self.cnodes.iter_mut() {
            let Some(cnode) = cnode_slot.object.as_mut() else {
                continue;
            };
            for slot_idx in 0..cnode.num_slots() {
                if let Some(slot_cap) = cnode.get(slot_idx) {
                    if slot_cap.cdt_node != CDT_NODE_NONE
                        && !cdt.is_valid_at(slot_cap.cdt_node, slot_cap.cdt_gen)
                    {
                        if slot_cap.cap_type == CapType::IoPort {
                            removed_ioport = true;
                        }
                        cnode.remove(slot_idx);
                        Self::note_swept_cap(&slot_cap, &mut released, &mut anchor_dead);
                        // §3.11.2: the caller's own root CNode is never a
                        // reclaim candidate -- the revoke of its self-cap
                        // stands, but the object is refused to reclaim
                        // (the current thread still runs under it).
                        if slot_cap.cap_type == CapType::CNode
                            && slot_cap.object_ref == root_cnode_id
                        {
                            continue;
                        }
                        // REV-03/REV-09 (ruling 10): a truncated candidate
                        // is real deferred work -- counted retained and
                        // flagged for the generic sweep, never silent.
                        if candidates
                            .push((
                                slot_cap.cap_type,
                                ObjectHandle {
                                    id: slot_cap.object_ref,
                                    generation: slot_cap.object_gen,
                                },
                            ))
                            .is_err()
                        {
                            omitted += 1;
                            mark_orphan_work();
                        }
                    }
                }
            }
        }
        drop(cdt);

        // R-19-3 §3.6: the reclaim pass runs AFTER the CDT guard is
        // dropped (the pass takes CDT internally and takes vCPU latches;
        // lock order is CAP_SPACE → CDT and CAP_SPACE → latch, never
        // CDT → latch). Phase A (authority removal) is done and
        // unconditional; Phase B (reclamation) is best-effort -- an object
        // that is not teardown-eligible is retained, not an error.
        // A-19-5 (ruling 10): `retained` counts every Phase-B omission
        // and failure -- truncated candidates, a refuse-mode reclaim-pass
        // error, helper refusals (accounted inside the pass). Revoke-mode
        // `reclaim_pass` is infallible at the interface: an internal `Err`
        // folds into `retained += candidates.len()` and flags orphan work --
        // never a silent zero.
        let mut retained = omitted;
        if !candidates.is_empty() {
            let tree: heapless::Vec<u64, 64> = heapless::Vec::new();
            match self.reclaim_pass(ReclaimScope {
                sever_inbound_root_edges: false,
                candidates: &candidates[..],
                tree: &tree,
                sweep_exempt_root: Some(root_cnode_id),
            }) {
                Ok(report) => {
                    retained += report.retained;
                    removed_ioport |= report.removed_ioport;
                }
                Err(_) => {
                    retained += candidates.len();
                    mark_orphan_work();
                }
            }
        }

        // R0.8 §4 (Phase 24.5c): post-sweep claim resolution -- the
        // anchor-death ↔ driver-death endpoint. A claim whose delivered
        // set is fully dead transitions on containment evidence:
        // confirmed → `Revoked` (record released, re-claimable);
        // unconfirmed → `RevokeIndeterminate` (GCP-6).
        self.resolve_swept_claims(&released, &anchor_dead);

        // Reclamation step 1: a sub-Untyped that lost its last child is
        // re-carvable (CAP_SPACE held; no PMM/EDIT lock taken).
        self.rewind_childless_sub_untypeds();

        Ok((removed_ioport, retained))
    }

    /// R0.8 §4 / Phase 24.5c sweep hygiene: a cap the revoke or teardown
    /// sweep just removed drops its claim binding -- the generation-exact
    /// `(cdt_node, cdt_gen)` key means a recycled node can never drop a
    /// new derivation's binding (§8/R-19-1). `released` collects every
    /// claim that lost a cap; `anchor_dead` the subset whose
    /// `BROKER_FACING` anchor died (claim death, §4.2 rule 3).
    fn note_swept_cap(
        slot_cap: &Capability,
        released: &mut heapless::Vec<(DeviceId, u32), { ownership::MAX_DEVICE_BINDINGS }>,
        anchor_dead: &mut heapless::Vec<(DeviceId, u32), { ownership::MAX_DEVICE_BINDINGS }>,
    ) {
        // P26-R5 / DQ-26-2: a swept WORKING `VirtioDevice` handle
        // releases its entry's mint-once latch -- the dead cap was the
        // latch's whole reason, so a gen-N+1 re-claim mints cleanly.
        // Runs before the binding read on purpose: an install-unwind
        // sweep sees no bindings yet and must still release.
        Self::release_swept_handoff_latch(slot_cap);
        let claims = ownership::bindings_of(slot_cap.cdt_node, slot_cap.cdt_gen);
        if claims.is_empty() {
            return;
        }
        // F-CNODE-1-13: a failed unbind leaves the swept cap's bindings
        // dangling -- flag it instead of swallowing, same as the released
        // arm below.
        if !ownership::unbind_cap(slot_cap.cdt_node, slot_cap.cdt_gen) {
            mark_orphan_work();
        }
        let is_broker_anchor = slot_cap.cap_type == CapType::Authority
            && u8::try_from(slot_cap.object_ref)
                .ok()
                .and_then(AuthorityGrantClass::from_u8)
                == Some(AuthorityGrantClass::BrokerFacing);
        // A swept edge may carry one binding per covered device
        // (F-24.8a-1) -- every claim it named loses a cap and enters
        // `released`; only the BROKER_FACING anchor's own (single) claim
        // can enter `anchor_dead`.
        for claim in claims.iter().copied() {
            if !released.contains(&claim) {
                if released.push(claim).is_err() {
                    mark_orphan_work();
                }
            }
            if is_broker_anchor && !anchor_dead.contains(&claim) {
                if anchor_dead.push(claim).is_err() {
                    mark_orphan_work();
                }
            }
        }
    }

    /// P26-R5 / DQ-26-2: release the handoff table's mint-once latch
    /// when a swept cap is a WORKING `VirtioDevice` handle -- an
    /// untagged `object_ref` is a `VIRTIO_DEVICES` index, the shape the
    /// claim mint and `SYS_VIRTIO_BIND` share (a tagged-inert claim
    /// handle's `CLAIM_HANDLE_TAG` bit excludes it here). Releasing a
    /// live-elsewhere handle's latch is still sound: a second mint must
    /// also pass `claim_state`, which stays `Live` until the claim's
    /// ownership record resolves in `resolve_swept_claims`.
    #[cfg(any(feature = "virtio", test))]
    fn release_swept_handoff_latch(slot_cap: &Capability) {
        if slot_cap.cap_type == CapType::VirtioDevice
            && slot_cap.object_ref & CLAIM_HANDLE_TAG == 0
        {
            crate::virtio::handoff::release_handed_off(slot_cap.object_ref);
        }
    }

    /// No handoff table exists on non-virtio profiles -- nothing releases.
    #[cfg(not(any(feature = "virtio", test)))]
    fn release_swept_handoff_latch(_slot_cap: &Capability) {}

    /// R0.8 §4 driver-death ↔ broker coupling (Phase 24.5c): resolve the
    /// claims a sweep touched.
    ///
    /// Phase A -- anchor death is unconditional claim death (§4.2 rule 3):
    /// every bound edge still live outside the anchor's CDT subtree is
    /// revoked and unbound, so cap-death never rests on the §1.4
    /// confinement assumption alone. (In production a bound cap can only
    /// live under the anchor or in the OwningRoot; the anchor's own
    /// binding is what survives a driver teardown -- the pre-sweep
    /// coupling in `reclaim_pass` handles that case explicitly.)
    ///
    /// Phase B -- a claim resolves only when its ENTIRE delivered set is
    /// dead (`bindings_remaining` empty): a partial loss -- a leaf
    /// `CNODE_REVOKE` -- leaves the record `Live`. Cap-death confirmed →
    /// containment: confirmed → `Revoked` (release; re-claimable, §4.4);
    /// unconfirmed → `RevokeIndeterminate` (GCP-6 -- never restores
    /// authority, blocks re-claim until late confirmation completes it).
    ///
    /// The transition names the swept generation exactly -- a stale
    /// binding can never transition a recycled claim.
    fn resolve_swept_claims(
        &mut self,
        released: &heapless::Vec<(DeviceId, u32), { ownership::MAX_DEVICE_BINDINGS }>,
        anchor_dead: &heapless::Vec<(DeviceId, u32), { ownership::MAX_DEVICE_BINDINGS }>,
    ) {
        for &(device, claim_gen) in anchor_dead.iter() {
            Self::kill_claim_edges(&device, claim_gen);
        }
        for &(device, claim_gen) in released.iter() {
            if ownership::owner_of(&device).map(|(live_gen, _)| live_gen) != Some(claim_gen) {
                continue;
            }
            if ownership::bindings_remaining(&device, claim_gen) {
                continue;
            }
            if self.claim_containment_confirmed(&device, claim_gen) {
                let _ = ownership::release_ownership(&device, claim_gen);
            } else {
                let _ = ownership::mark_claim_indeterminate(&device, claim_gen);
            }
        }
    }

    /// Kill every still-live bound edge of `(device, claim_gen)` --
    /// revokes the CDT edge and drops the binding. The caps themselves
    /// are corpses after this (they can never resolve); the sweeps
    /// collect them on their next pass -- killing an edge is live
    /// deferred sweep work, so it is flagged (REV-03's discipline: a
    /// corpse left behind must never be silent).
    fn kill_claim_edges(device: &DeviceId, claim_gen: u32) {
        for (node, edge_gen) in ownership::claim_binding_keys(device, claim_gen) {
            let mut cdt = CDT.lock();
            if cdt.is_valid_at(node, edge_gen) {
                cdt.revoke(node);
                mark_orphan_work();
            }
            drop(cdt);
            let _ = ownership::unbind_cap(node, edge_gen);
        }
        // 24.8b/F-2 (lane J seam): the dying claim's bound IRQ lines die
        // with it -- evict every BOUND_INTERRUPTS entry recorded under
        // this claim key so the lines return to circulation. Leaf call:
        // the registry never takes CAP_SPACE, and `unbind_irq_lines_for_claim`
        // takes only the registry lock.
        crate::syscall::unbind_irq_lines_for_claim(*device, claim_gen);
    }

    /// §4.2 containment evidence for a dying claim generation
    /// (Phase 24.5c). The only outstanding-DMA surface the object model
    /// can express is a `DmaDomain` created under the claim's bound
    /// authority -- while one is live the claim cannot be declared
    /// contained (its own teardown eligibility -- Quiesced or
    /// confirmed-Quarantined, A-16-5 -- is the evidence the pending
    /// revoke waits on). No live referencing domain ⇒ every domain the
    /// claim produced already reached a containment-confirming
    /// teardown, or none could be created because the claim declared no
    /// DMA scope (§4.2's vacuous case).
    ///
    /// Honesty boundary: this consults the software object's own
    /// evidence chain, not fresh IOMMU interrogation -- a domain that
    /// cannot prove device re-point stays `Quarantined`/unconfirmed and
    /// keeps the claim `Indeterminate` until an `iommu-program` backend
    /// exists (§10's hardware-gated row).
    fn claim_containment_confirmed(&self, device: &DeviceId, claim_gen: u32) -> bool {
        !self.dma_domains.iter().any(|slot| {
            slot.object.as_ref().map_or(false, |domain| {
                domain.claim_binding == Some((*device, claim_gen))
            })
        })
    }

    /// GCP-6 pending completion (§4.3 -- "a late confirmation can only
    /// move the record to `Revoked`"): an `Indeterminate` claim parked
    /// on containment evidence is re-checked when a `DmaDomain` that
    /// referenced it finishes a confirming teardown. Cap-death is
    /// already settled (bindings cannot regrow once the record left
    /// `Live`), so the last live reference dropping is the evidence --
    /// the record releases and the device becomes re-claimable.
    /// Runs inside whatever hold the free path already had.
    fn recheck_indeterminate_claim(&mut self, device: &DeviceId, claim_gen: u32) {
        if ownership::claim_state(device) != Some(ClaimRecordState::Indeterminate) {
            return;
        }
        if ownership::bindings_remaining(device, claim_gen) {
            return;
        }
        if self.claim_containment_confirmed(device, claim_gen) {
            let _ = ownership::complete_indeterminate_revoke(device, claim_gen);
        }
    }

    /// Atomically derive and deposit up to three IPC capabilities.
    ///
    /// All structural, authority, destination, and CDT-capacity checks happen
    /// before any receiver slot becomes visible. A-D1-1: SharedFrame now
    /// transfers under ADR-0002 -- the deposit moves the capability only
    /// (no mapping is created and no vspace is touched); the delivered
    /// window's install/uninstall doors are the only paths that commit
    /// side effects, and the cross-root rule is the Frame family's:
    /// a foreign `owner_cspace_root` delivers only on a REVOKE-bearing cap.
    /// REV-01: `receiver_root` is the exact registry handle of the
    /// receiver's root CNode -- a recycled slot is never a deposit target.
    /// SEND leg: the delivered copy is the resident cap verbatim.
    pub(crate) fn deposit_ipc_caps_transactional(
        &mut self,
        receiver_root: ObjectHandle,
        caps: &[Option<Capability>; 3],
        count: usize,
    ) -> Result<([u64; 3], usize), &'static str> {
        self.deposit_ipc_caps_plan_leg(
            receiver_root,
            caps,
            count,
            IpcDepositSlotPlan::FreeScan,
        )
    }

    /// IPC-FASE3 (ADR-IPC-FASE3): the REPLY leg's transactional deposit
    /// -- identical validation, CDT derivation, commit, AND delivered
    /// copy: the reply delivers the resident cap **verbatim** exactly
    /// like the send leg (the `rights ∩ {WRITE}` reply-only mint of
    /// F-CAP-REV-1-1 is removed -- rights are the sender's to delegate,
    /// not the kernel's to narrow; a server wanting to hand less
    /// derives a reduced cap first). The standing gates still apply
    /// verbatim -- `Authority` ban, GRANT per transferred cap,
    /// `OwningRoot` device-binding confinement, cross-root REVOKE.
    pub(crate) fn deposit_ipc_caps_reply_transactional(
        &mut self,
        receiver_root: ObjectHandle,
        caps: &[Option<Capability>; 3],
        count: usize,
    ) -> Result<([u64; 3], usize), &'static str> {
        self.deposit_ipc_caps_plan_leg(
            receiver_root,
            caps,
            count,
            IpcDepositSlotPlan::FreeScan,
        )
    }

    fn deposit_ipc_caps_plan_leg(
        &mut self,
        receiver_root: ObjectHandle,
        caps: &[Option<Capability>; 3],
        count: usize,
        slot_plan: IpcDepositSlotPlan,
    ) -> Result<([u64; 3], usize), &'static str> {
        if count > caps.len() {
            return Err("too many IPC capabilities");
        }
        if count == 0 {
            return Ok(([0; 3], 0));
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
        // R0.8 §1.4 (C1 / F-23-01): preflight binding capacity for every
        // bound cap before validation -- a legal deposit rebinds each
        // derived child, and a mid-commit capacity failure would strand
        // a partial deposit.
        let bound_caps: usize = caps[..count]
            .iter()
            .flatten()
            .map(|cap| ownership::bindings_of(cap.cdt_node, cap.cdt_gen).len())
            .sum();
        if bound_caps > 0 && ownership::claim_capacity_free().1 < bound_caps {
            return Err("device binding capacity exhausted");
        }
        let mut slots = [0u64; 3];
        let mut next_slot = 16usize;
        // IPC-FASE1: the window plan resolves the declared destination
        // CNode once -- inserts below target it, never the root scan.
        let window_dest = match slot_plan {
            IpcDepositSlotPlan::FreeScan => None,
            IpcDepositSlotPlan::Window { dest_cnode_id, .. } => {
                if self.cnode(dest_cnode_id).is_none() {
                    return Err("IPC window destination CNode is not live");
                }
                Some(dest_cnode_id)
            }
        };
        // IPC-FASE3 (ADR-IPC-FASE3): the *delivered* copies are the
        // resident caps verbatim for every leg -- the send/reply
        // narrowing split is gone; validation still runs before a
        // single destination slot is written (the fail-closed shape:
        // a refusal faults the whole deposit, never a partial install).
        let mut delivered: [Option<Capability>; 3] = [None, None, None];
        for index in 0..count {
            let cap = caps[index]
                .as_ref()
                .ok_or("missing IPC capability during transfer")?;
            if cap.cap_type == CapType::Null {
                return Err("null IPC capability during transfer");
            }
            // R0.8 §6 + F-23-01: `Authority` caps never transfer over IPC
            // -- unconditional, before the GRANT check, inside the
            // pre-commit validation loop so rejection is atomic (no
            // partial deposit).
            if cap.cap_type == CapType::Authority {
                return Err("Authority capabilities are not transferable over IPC");
            }
            // R0.8 §1.4: a device-resource cap deposits only into its
            // OwningRoot's CSpace under the live claim generation -- the
            // identical rule the CNode verbs enforce, applied to the IPC
            // channel. The receiver's root is the deposit's literal
            // destination root.
            let cap_bindings = ownership::bindings_of(cap.cdt_node, cap.cdt_gen);
            if !cap_bindings.is_empty() {
                let receiver_packed =
                    pack_owner_root(receiver_root.id, receiver_root.generation);
                for (device, bound_gen) in cap_bindings.iter().copied() {
                    match ownership::owner_of(&device) {
                        Some((live_gen, owner))
                            if live_gen == bound_gen && owner == receiver_packed => {}
                        _ => {
                            return Err(
                                "device-resource capability deposits only into the owning root"
                            );
                        }
                    }
                }
            }
            if !cap.has_right(CapRights::GRANT) {
                return Err("IPC capability missing GRANT right");
            }
            if cap.cap_type == CapType::SharedFrame {
                // A-D1-1 / ADR-0002: cap-only transfer -- no mapping is
                // created and no vspace is touched on this path; a
                // foreign-owner window delivers only with REVOKE.
                let owner_root = self
                    .sharedframe_owner_cspace_root(cap.object_ref)
                    .ok_or("invalid shared-frame object in IPC transfer")?;
                if owner_root != receiver_root && !cap.has_right(CapRights::REVOKE) {
                    return Err("SharedFrame IPC transfer across CSpaces requires REVOKE");
                }
            }
            if cap.cap_type == CapType::Frame {
                let owner_root = self
                    .frame_owner_cspace_root(cap.object_ref)
                    .ok_or("invalid frame object in IPC transfer")?;
                if owner_root != receiver_root && !cap.has_right(CapRights::REVOKE) {
                    return Err("Frame IPC transfer across CSpaces requires REVOKE");
                }
            }

            // R-19-1 (§1.4): the snapshot must name a live instance before
            // the transfer is prepared.
            if !self.cap_names_live_object(cap) {
                return Err("IPC source capability does not name a live object");
            }

            // IPC-FASE3 (ADR-IPC-FASE3): every gate above read the
            // *resident* cap (GRANT included -- the sender's authority
            // to delegate); the delivered copy is the resident
            // verbatim, on the reply leg exactly like the send leg.
            delivered[index] = Some(cap.clone());

            slots[index] = match slot_plan {
                IpcDepositSlotPlan::FreeScan => {
                    while next_slot < receiver.num_slots() && !receiver.is_empty(next_slot) {
                        next_slot += 1;
                    }
                    if next_slot >= receiver.num_slots() {
                        return Err("receiver CSpace has no free IPC capability slot");
                    }
                    let s = next_slot as u64;
                    next_slot += 1;
                    s
                }
                IpcDepositSlotPlan::Window { first_slot, .. } => {
                    (first_slot + index) as u64
                }
            };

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

        let mut derived_nodes = [(CDT_NODE_NONE, GEN_NONE); 3];
        {
            let mut cdt = CDT.lock();
            #[cfg(feature = "r01b-runtime-ipc")]
            if super::ipc_test::take(super::ipc_test::BEFORE_CDT_PREPARE) {
                return Err("R0.1B.3 injected failure before CDT preparation");
            }
            if cdt.available() < count {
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
                let node = if cap.cdt_node == CDT_NODE_NONE {
                    cdt.create_root()
                } else {
                    cdt.derive(cap.cdt_node)
                };
                let Some(node) = node else {
                    // NF-C1-1: the deposit must be all-or-nothing -- a
                    // mid-loop allocation failure revokes every node
                    // prepared so far before returning.
                    for prev in derived_nodes.iter().take(index) {
                        if prev.0 != CDT_NODE_NONE {
                            cdt.revoke(prev.0);
                        }
                    }
                    return Err("failed to allocate IPC capability CDT node");
                };
                derived_nodes[index] = node;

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

        // All validation passed and every fallible step is behind us --
        // propagate each bound cap's device binding to its derived child
        // so the deposited cap stays confined (the capacity was
        // preflighted above; a failure here is unreachable but the
        // propagation is still checked and unwound all-or-nothing).
        for index in 0..count {
            let source = caps[index].as_ref().expect("validated IPC cap");
            if !ownership::bindings_of(source.cdt_node, source.cdt_gen).is_empty()
                && ownership::rebind_cap(
                    source.cdt_node,
                    source.cdt_gen,
                    derived_nodes[index].0,
                    derived_nodes[index].1,
                )
                .is_err()
            {
                for prev in derived_nodes.iter().take(index) {
                    ownership::unbind_cap(prev.0, prev.1);
                }
                let mut cdt = CDT.lock();
                for node in derived_nodes.iter().take(count) {
                    if node.0 != CDT_NODE_NONE {
                        cdt.revoke(node.0);
                    }
                }
                return Err("device binding propagation failed");
            }
        }

        let insert_cnode_id = window_dest.unwrap_or(receiver_root.id);
        let receiver = self
            .cnode_mut(insert_cnode_id)
            .ok_or("receiver deposit CNode disappeared during IPC transfer")?;
        for index in 0..count {
            let mut derived = delivered[index]
                .as_ref()
                .expect("validated IPC cap")
                .clone();
            derived.cdt_node = derived_nodes[index].0;
            derived.cdt_gen = derived_nodes[index].1;
            // Funnel parity (F-CAP-1-12): the deposit clones a funneled
            // source under commit-time gen-exact revalidation and
            // stamps a freshly derived CDT child -- the install keeps
            // every funnel invariant the source carried.
            let replaced = receiver.insert(slots[index] as usize, derived)?;
            debug_assert!(replaced.is_none());
        }
        Ok((slots, count))
    }

    /// NF-C1-1 (Phase 20.8): structurally-atomic IPC cap-deposit → commit.
    ///
    /// Under the ratified lock order `CAP_SPACE` (held by `&mut self`) →
    /// `THREADS[peer_idx]`, recheck the peer's generation/state/timeout
    /// flag, run `plan`, deposit the planned caps, then `commit` -- all
    /// in one combined hold. The timeout/destroy path takes the same
    /// `THREADS[peer_idx]` lock before mutating peer state, so no state
    /// change can interpose between the recheck and the commit: the
    /// window is closed by construction, not by retry or rollback.
    ///
    /// `deposit_root` selects the receiving CSpace root: `None` reads
    /// the peer's own `cspace_root` in-hold (sender → receiver
    /// delivery); `Some(root)` deposits into an explicit root -- used
    /// when the receiver is the *current* thread, whose root is stable
    /// and is fetched before taking `CAP_SPACE`.
    ///
    /// On the `deposit_root = Some(root)` arms the DEPOSIT OWNER is
    /// the *current* thread (the receive-path rule), so its bound
    /// ipc-buffer phys is fetched by this wrapper via
    /// `ipc_deposit_owner_window_phys` -- before the leg's
    /// `THREADS[peer]` hold -- and carried into the leg as the
    /// `window_phys` window source, where it is re-read + revalidated
    /// inside the hold. When `deposit_root` is `None` the deposit
    /// owner IS the peer and the consult stays on the peer's own
    /// `tcb.ipc_buffer` under the lock.
    ///
    /// `plan` runs in-hold after the recheck and before the deposit --
    /// the place for per-arm pre-deposit validation (queued-message
    /// reads, saved-frame checks). Any `Err` aborts before a single
    /// destination slot is written. `commit` runs in-hold after a
    /// successful deposit and receives the assigned slots. A failure
    /// can therefore never leave caps installed without the commit,
    /// nor a commit without its caps.
    ///
    /// The closures execute with both `CAP_SPACE` and `THREADS[peer]`
    /// held -- they must not take further locks.
    pub fn ipc_deposit_and_commit<P, C, R>(
        &mut self,
        peer_idx: usize,
        peer_generation: u64,
        expected_state: crate::sched::tcb::ThreadState,
        deposit_root: Option<ObjectHandle>,
        plan: P,
        commit: C,
    ) -> Result<([u64; 3], usize, R), DepositCommitError>
    where
        P: FnOnce(
            &mut crate::sched::tcb::Tcb,
        ) -> Result<([Option<Capability>; 3], usize), &'static str>,
        C: FnOnce(&mut crate::sched::tcb::Tcb, [u64; 3], usize) -> R,
    {
        // IPC-FASE1 / F-IPC1-REV-1 (corr): with an explicit
        // `deposit_root` the deposit owner is the *current* thread
        // (the receive-path rule), so its bound ipc-buffer phys is
        // fetched here -- before the leg's THREADS[peer] lock -- and
        // carried into the leg as the window source.
        let window_phys =
            ipc_deposit_owner_window_phys(deposit_root.is_some());
        self.ipc_deposit_commit_leg(
            peer_idx,
            peer_generation,
            expected_state,
            deposit_root,
            window_phys,
            plan,
            commit,
        )
    }

    /// IPC-FASE3 (ADR-IPC-FASE3): the REPLY leg's deposit+commit --
    /// identical atomicity contract as `ipc_deposit_and_commit` (the
    /// same peer recheck, plan, deposit, commit in one combined hold);
    /// the deposited caps deliver the resident rights verbatim (the
    /// reply-only `∩{WRITE}` mint is removed).
    pub fn ipc_reply_deposit_and_commit<P, C, R>(
        &mut self,
        peer_idx: usize,
        peer_generation: u64,
        expected_state: crate::sched::tcb::ThreadState,
        deposit_root: Option<ObjectHandle>,
        plan: P,
        commit: C,
    ) -> Result<([u64; 3], usize, R), DepositCommitError>
    where
        P: FnOnce(
            &mut crate::sched::tcb::Tcb,
        ) -> Result<([Option<Capability>; 3], usize), &'static str>,
        C: FnOnce(&mut crate::sched::tcb::Tcb, [u64; 3], usize) -> R,
    {
        // IPC-FASE1 / F-IPC1-REV-1 (corr): same owner-window fetch as
        // `ipc_deposit_and_commit` -- the explicit-`deposit_root`
        // owner is the current thread.
        let window_phys =
            ipc_deposit_owner_window_phys(deposit_root.is_some());
        self.ipc_deposit_commit_leg(
            peer_idx,
            peer_generation,
            expected_state,
            deposit_root,
            window_phys,
            plan,
            commit,
        )
    }

    fn ipc_deposit_commit_leg<P, C, R>(
        &mut self,
        peer_idx: usize,
        peer_generation: u64,
        expected_state: crate::sched::tcb::ThreadState,
        deposit_root: Option<ObjectHandle>,
        window_phys: Option<PhysAddr>,
        plan: P,
        commit: C,
    ) -> Result<([u64; 3], usize, R), DepositCommitError>
    where
        P: FnOnce(
            &mut crate::sched::tcb::Tcb,
        ) -> Result<([Option<Capability>; 3], usize), &'static str>,
        C: FnOnce(&mut crate::sched::tcb::Tcb, [u64; 3], usize) -> R,
    {
        let Some(peer_slot) = crate::sched::scheduler::THREADS.get(peer_idx) else {
            return Err(DepositCommitError::PeerGone("IPC peer index out of range"));
        };
        let mut guard = peer_slot.lock();
        let Some(entry) = guard.as_mut() else {
            return Err(DepositCommitError::PeerGone("IPC peer TCB slot is empty"));
        };
        let tcb = &mut entry.tcb;
        if tcb.generation != peer_generation
            || tcb.state != expected_state
            || tcb.ipc_timed_out
        {
            return Err(DepositCommitError::PeerGone(
                "IPC peer expired or was recycled in the commit window",
            ));
        }
        let (caps, count) = plan(tcb).map_err(DepositCommitError::Rejected)?;
        let owner_is_peer = deposit_root.is_none();
        let root = match deposit_root {
            Some(root) => root,
            None => tcb
                .cspace_root
                .as_ref()
                .map(|cap| cap.object_handle())
                .ok_or(DepositCommitError::PeerGone(
                    "IPC peer has no CSpace root",
                ))?,
        };
        // IPC-FASE1 / F-IPC1-REV-1 (corr): a bound receiver deposits
        // through its declared receive window -- the DEPOSIT OWNER's
        // declared window, not the commit peer's. With an explicit
        // `deposit_root` the owner is outside the peer lock, so the
        // wrappers fetched its binding phys into `window_phys` before
        // this hold (the receive-path arms); when the peer IS the
        // owner (`deposit_root = None`) the consult stays on
        // `tcb.ipc_buffer`. Either way the window is read and
        // revalidated inside this same `CAP_SPACE -> THREADS[peer]`
        // hold (the Fase-1 revalidation rule), after the pre-pop
        // consult and before a single destination slot is written.
        let owner_window_phys = if owner_is_peer {
            tcb.ipc_buffer.as_ref().map(|b| b.phys)
        } else {
            window_phys
        };
        let slot_plan = match owner_window_phys {
            Some(phys) if count > 0 => {
                let window = crate::ipc::buffer::read_recv_window(phys);
                let (dest_cnode_id, first_slot) = self
                    .resolve_ipc_window(root.id, &window, count)
                    .map_err(DepositCommitError::WindowRefused)?;
                IpcDepositSlotPlan::Window {
                    dest_cnode_id,
                    first_slot,
                }
            }
            _ => IpcDepositSlotPlan::FreeScan,
        };
        let (slots, deposited) = if count == 0 {
            ([0; 3], 0)
        } else {
            self.deposit_ipc_caps_plan_leg(root, &caps, count, slot_plan)
                .map_err(DepositCommitError::Deposit)?
        };
        let result = commit(tcb, slots, deposited);
        // a-sch-corr (F-SCH-1-3): the waiter's wait ended at commit --
        // disarm its armed deadline under this same hold. A queued
        // TimerEvent that fires later now skips this thread instead of
        // marking a timeout on a delivery that already committed.
        tcb.ipc_deadline = 0;
        Ok((slots, deposited, result))
    }

    // ── IPC-FASE1 -- receive-window machinery ─────────────────────────

    /// Resolve a declared receive window inside `root_id` to a
    /// destination CNode id + validated first slot: `slot_count` must
    /// cover `count`, `dest_cnode_cptr` must resolve to a live CNode
    /// with insert authority (the `SYS_CNODE_COPY` destination
    /// discipline -- `resolve_dest_cnode`), and every slot
    /// `[first_slot, first_slot + count)` must be inside the CNode and
    /// empty. The result carries only what the deposit needs -- the
    /// revalidation runs inside the caller's `CAP_SPACE` hold.
    fn resolve_ipc_window(
        &self,
        root_id: u64,
        window: &crate::ipc::buffer::IpcRecvWindow,
        count: usize,
    ) -> Result<(u64, usize), &'static str> {
        if (window.slot_count as usize) < count {
            return Err("declared receive window cannot hold the transferred capabilities");
        }
        let first_slot: usize = window
            .first_slot
            .try_into()
            .map_err(|_| "declared receive window first_slot out of range")?;
        let dest = self.resolve_dest_cnode(root_id, window.dest_cnode_cptr)?;
        for i in 0..count {
            let slot = first_slot
                .checked_add(i)
                .ok_or("declared receive window slot index overflow")?;
            self.destination_slot_is_empty(dest.object_ref, slot)?;
        }
        Ok((dest.object_ref, first_slot))
    }

    /// IPC-FASE1 -- the receiver-side window consult shared by every
    /// checked endpoint op: `true` when `receiver_idx` can hold
    /// `caps_needed` transferred caps. An UNBUFFERED receiver always
    /// fits (the legacy path -- the deposit free-scans its root). A
    /// buffered receiver fits iff its declared window covers
    /// `caps_needed` inside a live, insert-writable destination CNode
    /// of its own root. `THREADS[receiver_idx]` is taken under the
    /// caller's `CAP_SPACE` hold -- the standing lock order.
    pub(crate) fn ipc_recv_window_fits(&self, receiver_idx: usize, caps_needed: usize) -> bool {
        if caps_needed == 0 {
            return true;
        }
        let info = crate::sched::scheduler::with_tcb_mut(receiver_idx, |tcb| {
            (
                tcb.ipc_buffer,
                tcb.cspace_root.as_ref().map(|cap| cap.object_handle()),
            )
        });
        let Some((binding, root)) = info else {
            return false;
        };
        let Some(binding) = binding else {
            return true;
        };
        let Some(root) = root else {
            return false;
        };
        let window = crate::ipc::buffer::read_recv_window(binding.phys);
        self.resolve_ipc_window(root.id, &window, caps_needed).is_ok()
    }

    /// IPC-FASE1 rules 1/2/5 -- the checked send-side rendezvous
    /// (`SYS_SEND`): peek the first deliverable receiver, consult its
    /// declared window against the sender's caps, and only then run the
    /// ordinary `ep.send` -- all inside this single `CAP_SPACE` hold, so
    /// the consult and the pop are atomic. A refused head receiver is
    /// NEVER popped, requeued, or skipped (FIFO and `ipc_block_seq`
    /// untouched); the sender learns `SYS_ERR_IPC_NO_RECV_SLOTS`.
    pub(crate) fn ipc_endpoint_send_window_checked(
        &mut self,
        ep_ref: u64,
        sender_idx: usize,
        msg: crate::ipc::message::MessageRegisters,
        badge: u64,
    ) -> Option<IpcSendOutcome> {
        let head = self
            .endpoint_mut(ep_ref)?
            .peek_recv_candidate();
        if let Some(receiver_idx) = head {
            if !self.ipc_recv_window_fits(receiver_idx, msg.info.extra_caps) {
                return Some(IpcSendOutcome::WindowRefused);
            }
        }
        let ep = self.endpoint_mut(ep_ref)?;
        Some(match ep.send(sender_idx, msg, badge) {
            crate::ipc::endpoint::SendResult::Delivered {
                receiver_idx,
                delivered_msg,
            } => IpcSendOutcome::Delivered {
                receiver_idx,
                delivered_msg,
                peer: ep.take_last_delivered(),
            },
            crate::ipc::endpoint::SendResult::Blocked => IpcSendOutcome::Blocked,
            // `ep.send` never produces WouldBlock -- that variant
            // belongs to `send_nb`'s door alone. FaultRecorded is the
            // `send_fault` door's shape, never an ordinary send's.
            crate::ipc::endpoint::SendResult::WouldBlock => {
                unreachable!("blocking send reported WouldBlock")
            }
            crate::ipc::endpoint::SendResult::FaultRecorded => {
                unreachable!("ordinary send recorded a fault notification")
            }
        })
    }

    /// IPC-FASE2 -- `SYS_NBSEND`'s checked door: the same atomic
    /// peek-consult under `CAP_SPACE` (a refused head receiver still
    /// answers `NO_RECV_SLOTS` -- the veto is on the delivery, not on
    /// the door), then `ep.send_nb`: deliver or refuse, never queue.
    /// `send_nb` cannot yield `Blocked`, so a `Blocked` result is a
    /// broken invariant, not a caller-visible shape.
    pub(crate) fn ipc_endpoint_send_nb_window_checked(
        &mut self,
        ep_ref: u64,
        sender_idx: usize,
        msg: crate::ipc::message::MessageRegisters,
        badge: u64,
    ) -> Option<IpcSendOutcome> {
        let head = self
            .endpoint_mut(ep_ref)?
            .peek_recv_candidate();
        if let Some(receiver_idx) = head {
            if !self.ipc_recv_window_fits(receiver_idx, msg.info.extra_caps) {
                return Some(IpcSendOutcome::WindowRefused);
            }
        }
        let ep = self.endpoint_mut(ep_ref)?;
        Some(match ep.send_nb(sender_idx, msg, badge) {
            crate::ipc::endpoint::SendResult::Delivered {
                receiver_idx,
                delivered_msg,
            } => IpcSendOutcome::Delivered {
                receiver_idx,
                delivered_msg,
                peer: ep.take_last_delivered(),
            },
            crate::ipc::endpoint::SendResult::WouldBlock => IpcSendOutcome::WouldBlock,
            crate::ipc::endpoint::SendResult::Blocked => {
                unreachable!("non-blocking send reported Blocked")
            }
            crate::ipc::endpoint::SendResult::FaultRecorded => {
                unreachable!("non-blocking send recorded a fault notification")
            }
        })
    }

    /// IPC-FASE1 rules 1/2/5 -- the checked receive-pop (`SYS_CALL`):
    /// same atomic consult against `pop_recv`'s candidate, then the
    /// ordinary pop -- the CALL arm keeps its existing delivery shape.
    /// `WindowRefused` means the client returns `SYS_ERR_IPC_NO_RECV_SLOTS`
    /// without entering the reply wait.
    pub(crate) fn ipc_endpoint_call_pop_checked(
        &mut self,
        ep_ref: u64,
        caps_needed: usize,
    ) -> Option<IpcCallPop> {
        let head = self
            .endpoint_mut(ep_ref)?
            .peek_recv_candidate();
        if let Some(receiver_idx) = head {
            if !self.ipc_recv_window_fits(receiver_idx, caps_needed) {
                return Some(IpcCallPop::WindowRefused);
            }
        }
        let ep = self.endpoint_mut(ep_ref)?;
        Some(match ep.pop_recv() {
            Some(peer) => IpcCallPop::Popped(peer),
            None => {
                // orch4-smprace: the door's fallback `send` runs under a
                // second hold -- stamp it (see `endpoint::CALL_FALLBACK_EP`).
                ep.arm_call_fallback();
                IpcCallPop::Empty
            }
        })
    }

    /// IPC-FASE1 rule 3 -- the refused-sender sweep shared by the
    /// receive-side checked ops: while `receiver_idx` is buffered, each
    /// queued sender whose caps its declared window cannot hold is
    /// dequeued, stamped `pending_send_error = SYS_ERR_IPC_NO_RECV_SLOTS`,
    /// and collected in `refused` -- the caller unblocks them after
    /// dropping the hold. The receiver proceeds to the next sender or
    /// blocks; `RECV` never errors because of a sender.
    fn ipc_skip_refused_senders(
        &mut self,
        ep_ref: u64,
        receiver_idx: usize,
        refused: &mut heapless::Vec<usize, { crate::sched::scheduler::MAX_THREADS }>,
    ) -> Option<()> {
        loop {
            let head = self
                .endpoint_mut(ep_ref)?
                .peek_send_candidate();
            let Some(sender_idx) = head else { break };
            let caps_needed = crate::sched::scheduler::with_tcb_mut(sender_idx, |tcb| {
                tcb.ipc_message.info.extra_caps
            })
            .unwrap_or(0);
            if self.ipc_recv_window_fits(receiver_idx, caps_needed) {
                break;
            }
            // Refused: dequeue the sender and stamp the typed error;
            // the receiver proceeds to the next sender or blocks.
            self.endpoint_mut(ep_ref)?.remove_thread(sender_idx);
            crate::sched::scheduler::with_tcb_mut(sender_idx, |tcb| {
                tcb.pending_send_error = Some(crate::syscall::SYS_ERR_IPC_NO_RECV_SLOTS);
            });
            let _ = refused.push(sender_idx);
        }
        Some(())
    }

    /// IPC-FASE1 rule 3 -- the window-checked receive (`SYS_RECV`, the
    /// receive legs of `SYS_REPLY_RECV`): refuse-sweep, then the
    /// ordinary `receive` against the remaining queue.
    /// Returns `None` when the endpoint object is gone, like
    /// `with_endpoint_mut`'s absent arm.
    pub(crate) fn ipc_endpoint_recv_window_checked(
        &mut self,
        ep_ref: u64,
        receiver_idx: usize,
        refused: &mut heapless::Vec<usize, { crate::sched::scheduler::MAX_THREADS }>,
    ) -> Option<crate::ipc::endpoint::ReceiveResult> {
        self.ipc_skip_refused_senders(ep_ref, receiver_idx, refused)?;
        self.endpoint_mut(ep_ref).map(|ep| ep.receive(receiver_idx))
    }

    /// IPC-FASE2 -- `SYS_NBRECV`'s checked door: the refused-sender
    /// sweep runs unchanged (a buffered caller still wakes refused
    /// senders -- the veto is on the delivery, not on the door), then
    /// `ep.receive_nb`: take the head sender or refuse with
    /// `WouldBlock`, never queue.
    pub(crate) fn ipc_endpoint_recv_nb_window_checked(
        &mut self,
        ep_ref: u64,
        receiver_idx: usize,
        refused: &mut heapless::Vec<usize, { crate::sched::scheduler::MAX_THREADS }>,
    ) -> Option<crate::ipc::endpoint::ReceiveResult> {
        self.ipc_skip_refused_senders(ep_ref, receiver_idx, refused)?;
        self.endpoint_mut(ep_ref).map(|ep| ep.receive_nb(receiver_idx))
    }

    /// IPC-FASE1 rule 3 -- the window-checked `pop_send` (SYS_REPLY_RECV's
    /// next-client leg): refuse-sweep, then the ordinary pop.
    /// Returns `None` when the endpoint object is gone; the inner
    /// `Option` is the popped peer (or `None` when the queue emptied).
    pub(crate) fn ipc_endpoint_pop_send_window_checked(
        &mut self,
        ep_ref: u64,
        receiver_idx: usize,
        refused: &mut heapless::Vec<usize, { crate::sched::scheduler::MAX_THREADS }>,
    ) -> Option<Option<crate::ipc::endpoint::PoppedPeer>> {
        self.ipc_skip_refused_senders(ep_ref, receiver_idx, refused)?;
        self.endpoint_mut(ep_ref).map(|ep| ep.pop_send())
    }

    /// IPC-FASE1 -- resolve a `SYS_TCB_SET_IPC_BUFFER` frame cptr in
    /// `root_id` (the CALLER's root post-F-LS-6): `CapType::Frame`,
    /// `READ | WRITE | GRANT`, a live page-sized object (one page
    /// covers `IpcBufferAbi`). The GRANT leg is the delegation check:
    /// installing a binding into another thread's TCB hands the
    /// frame's kernel-write window across a domain boundary, so the
    /// caller's own cap must be grantable. Returns
    /// `(frame object id, phys base)`.
    pub(crate) fn resolve_ipc_buffer_frame(
        &self,
        root_id: u64,
        frame_cptr: u64,
    ) -> Result<(u64, PhysAddr), &'static str> {
        let cap = self
            .lookup_slot_cap(root_id, frame_cptr)
            .ok_or("invalid IPC buffer frame capability pointer")?;
        if cap.cap_type != CapType::Frame {
            return Err("IPC buffer capability is not a Frame");
        }
        if !cap.has_right(CapRights::READ)
            || !cap.has_right(CapRights::WRITE)
            || !cap.has_right(CapRights::GRANT)
        {
            return Err("IPC buffer frame requires READ | WRITE | GRANT");
        }
        if !self.cap_names_live_object(&cap) {
            return Err("IPC buffer frame does not name a live object");
        }
        let frame = self
            .frame_object(cap.object_ref)
            .ok_or("IPC buffer frame object is absent")?;
        if frame.size_bits() < 12 {
            return Err("IPC buffer frame must be at least one page");
        }
        Ok((cap.object_ref, frame.phys_base()))
    }

    #[cfg(test)]
    pub(crate) fn test_create_cnode(&mut self, radix_bits: u8) -> Result<u64, &'static str> {
        self.alloc_cnode(CNode::new(radix_bits, 0, 0).ok_or("test CNode allocation failed")?)
            .map(|h| h.id)
    }

    /// R-19-1: `Capability::new` fixtures in host tests name a registry
    /// index directly (e.g. `Endpoint` at `object_ref 0xA1`).  Under the
    /// generation-checked funnel such a cap can resolve only when a live
    /// object occupies the named slot, so materialize a default object for
    /// the trivially constructible object types.  Types without a cheap
    /// default (CNode, Untyped, Tcb, Vm-family, DmaDomain) stay inert --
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
                // F-CNODE-1-5: documented-dead arm -- place() does not
                // skip GEN_RETIRED slots the way the alloc arms do, but
                // none can reach it empty: the sentinel is minted only
                // inside the overflow arms themselves and the cfg(test)
                // dma_domains-only seeder -- a table place() never visits --
                // and a legit climb to it lands the object installed
                // (place() early-returns on `object.is_some()`). Kept as
                // a drift witness for callers grepping the retirement
                // shape.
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
                            owner_cspace_root: ObjectHandle::NONE,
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
        self.insert_cap_slot(cnode_id, slot, cap)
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
            TableId::SharedFrame => Self::slot(&self.shared_frames, id).map(|s| s.generation),
        }
    }

    #[cfg(test)]
    pub(crate) fn test_slot_cap(&self, cnode_id: u64, slot: usize) -> Option<Capability> {
        self.cnode(cnode_id)?.get(slot)
    }

    /// F-CNODE-1-1 test seam: the CDT edge `(cdt_node, cdt_gen)` of the
    /// first live cap naming untyped `untyped_id` installed anywhere in
    /// this space's cnodes. The SYS_RETYPE door carries the resolved
    /// source cap's edge verbatim; fixtures install a single untyped cap,
    /// so the first hit is that cap. `(CDT_NODE_NONE, GEN_NONE)` when no
    /// live cap names the untyped -- the edge-less (root-mint) path.
    #[cfg(test)]
    pub(crate) fn test_untyped_cap_edge(&self, untyped_id: u64) -> (u32, u32) {
        for slot in self.cnodes.iter() {
            let Some(cnode) = slot.object.as_ref() else {
                continue;
            };
            for s in 0..cnode.num_slots() {
                if let Some(cap) = cnode.get(s) {
                    if cap.cap_type == CapType::Untyped
                        && cap.object_ref == untyped_id
                        && self.cap_names_live_object(&cap)
                    {
                        return (cap.cdt_node, cap.cdt_gen);
                    }
                }
            }
        }
        (CDT_NODE_NONE, GEN_NONE)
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
            .map(|_| ())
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

    /// Vm-family registry occupancy `(vms, vcpus, gmems)` -- the R0.5 host
    /// tests use it for the no-half-created-object assertion.
    #[cfg(test)]
    pub(crate) fn test_vm_family_counts(&self) -> (usize, usize, usize) {
        (
            self.vms.iter().filter_map(|s| s.object.as_ref()).count(),
            self.vcpus.iter().filter_map(|s| s.object.as_ref()).count(),
            self.gmems.iter().filter_map(|s| s.object.as_ref()).count(),
        )
    }

    /// F-20-6 test helper: allocate an `IpcEndpoint` object and install
    /// its capability at `slot` of `cnode_id`.
    #[cfg(test)]
    pub(crate) fn test_create_endpoint(
        &mut self,
        cnode_id: u64,
        slot: usize,
    ) -> Result<u64, &'static str> {
        let handle = self.alloc_endpoint(crate::ipc::endpoint::IpcEndpoint::new())?;
        self.insert_cap_slot(
            cnode_id,
            slot,
            Capability::for_object(CapType::Endpoint, CapRights::ALL, handle),
        )
        .map(|_| handle.id)
    }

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
        )
        .map(|_| handle.id)
    }

    /// Test helper to mint a 4 KiB `Frame` object and a cap for it in
    /// `cnode_id`/`slot`. The physical base is a fixed test address; the
    /// owner root is left `ObjectHandle::NONE` -- the `gmem_map` share
    /// gate reads it as foreign, so only a `REVOKE`-bearing fixture cap
    /// (the `ALL` this helper stamps) maps.
    #[cfg(test)]
    pub(crate) fn test_create_frame(
        &mut self,
        cnode_id: u64,
        slot: usize,
    ) -> Result<u64, &'static str> {
        let frame = FrameObject {
            phys_base: PhysAddr::new(0x1_0000_0000u64 + (slot as u64 * 0x1000)),
            size_bits: crate::syscall::FRAME_OBJECT_SIZE_BITS_4K,
            owner_cspace_root: ObjectHandle::NONE,
            mappings: [None; MAX_MAPPINGS],
            dma_ref_count: 0,
            pmm_order: None,
        };
        let handle = self.alloc_frame(frame)?;
        self.insert_cap_slot(
            cnode_id,
            slot,
            Capability::for_object(CapType::Frame, CapRights::ALL, handle),
        )
        .map(|_| handle.id)
    }

    /// A-D1-2 test helper: mint a 2 MiB `Frame` object and a cap for it
    /// in `cnode_id`/`slot`. The physical base is 2 MiB-aligned -- the
    /// huge leg's backing object. Same `ObjectHandle::NONE` owner and
    /// `ALL` rights as `test_create_frame`.
    #[cfg(test)]
    pub(crate) fn test_create_frame_2m(
        &mut self,
        cnode_id: u64,
        slot: usize,
    ) -> Result<u64, &'static str> {
        let frame = FrameObject {
            phys_base: PhysAddr::new(0x2_0000_0000u64 + (slot as u64 * 0x20_0000)),
            size_bits: crate::syscall::FRAME_OBJECT_SIZE_BITS_2M,
            owner_cspace_root: ObjectHandle::NONE,
            mappings: [None; MAX_MAPPINGS],
            dma_ref_count: 0,
            pmm_order: None,
        };
        let handle = self.alloc_frame(frame)?;
        self.insert_cap_slot(
            cnode_id,
            slot,
            Capability::for_object(CapType::Frame, CapRights::ALL, handle),
        )
        .map(|_| handle.id)
    }

    /// A-D1-5 test helper: mint a 1 GiB `Frame` object and a cap for
    /// it in `cnode_id`/`slot`. The physical base is 1 GiB-aligned --
    /// the gigantic leg's backing object. Same `ObjectHandle::NONE`
    /// owner and `ALL` rights as `test_create_frame`.
    #[cfg(test)]
    pub(crate) fn test_create_frame_1g(
        &mut self,
        cnode_id: u64,
        slot: usize,
    ) -> Result<u64, &'static str> {
        let frame = FrameObject {
            phys_base: PhysAddr::new(0x4_0000_0000u64 + (slot as u64 * 0x4000_0000)),
            size_bits: crate::syscall::FRAME_OBJECT_SIZE_BITS_1G,
            owner_cspace_root: ObjectHandle::NONE,
            mappings: [None; MAX_MAPPINGS],
            dma_ref_count: 0,
            pmm_order: None,
        };
        let handle = self.alloc_frame(frame)?;
        self.insert_cap_slot(
            cnode_id,
            slot,
            Capability::for_object(CapType::Frame, CapRights::ALL, handle),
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

    /// A-D1-1 test helper: allocate a `SharedFrame` window object without
    /// installing a cap (object-layer assertions read it back through
    /// `sharedframe_object`/`test_slot_generation`).
    #[cfg(test)]
    pub(crate) fn test_alloc_sharedframe(
        &mut self,
        gmem_id: u64,
        gmem_generation: u32,
        gpa_base: u64,
        len_pages: u32,
        owner_cspace_root: ObjectHandle,
    ) -> Result<ObjectHandle, &'static str> {
        self.alloc_sharedframe(SharedFrameObject::new(
            gmem_id,
            gmem_generation,
            gpa_base,
            len_pages,
            owner_cspace_root,
            None,
        ))
        .map_err(|_| "SharedFrame allocation failed")
    }

    /// A-D1-1 test helper: live `SharedInstall` count on a window.
    #[cfg(test)]
    pub(crate) fn test_sharedframe_install_count(&self, id: u64) -> usize {
        self.sharedframe_object(id)
            .map(|sf| sf.installed().iter().flatten().count())
            .unwrap_or(0)
    }

    /// A-D1-3 test helper: run the destroy cascade on a `SharedFrame`
    /// through the same `free_sharedframe` arm the orphan sweep calls --
    /// the install sweep (and with it `drop_shared_dma_record`) runs
    /// verbatim.
    #[cfg(test)]
    pub(crate) fn test_free_sharedframe(&mut self, handle: ObjectHandle) -> bool {
        let mut report = DestroyCspaceReport::empty();
        self.free_sharedframe(handle, &mut report)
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
    /// at `id` -- tests that exercise `object_referenced*`/`reclaim_pins`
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

    /// F-20-2 test helper: free a `CNode` object so the next
    /// `test_create_cnode` recycles the index at generation+1 -- the
    /// revoke+recycle window the `ObjectHandle` entry gates close.
    #[cfg(test)]
    pub(crate) fn test_free_cnode(&mut self, id: u64) {
        if let Some(slot) = Self::slot_mut(&mut self.cnodes, id) {
            slot.object = None;
        }
    }

    /// F-20-2 test helper: free an `Untyped` object so the next
    /// `alloc_untyped` recycles the index at generation+1.
    #[cfg(test)]
    pub(crate) fn test_free_untyped(&mut self, id: u64) {
        if let Some(slot) = Self::slot_mut(&mut self.untypeds, id) {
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
    /// edge, exposing the R-19-1 `(node, gen)` tuple.
    #[cfg(test)]
    pub(crate) fn test_derive_cdt_node(
        parent: u32,
        parent_gen: u32,
    ) -> Result<(u32, u32), &'static str> {
        Self::derive_cdt_node(parent, parent_gen)
    }

    pub(crate) fn tcb(&self, id: u64) -> Option<&TcbObject> {
        Self::get_object(&self.tcbs, id)
    }

    pub fn caller_has_tcb_write_cap_for_vspace(
        &self,
        caller_root: ObjectHandle,
        target_vspace: PhysAddr,
    ) -> bool {
        if !self.slot_matches_handle(CapType::CNode, caller_root) {
            return false;
        }
        // F-CL-5: the scan walks the caller's whole reachable cnode
        // tree, not just top-level slots -- a Tcb+WRITE cap parked in a
        // child CNode authorizes the same as a root-slot one. The walk
        // is the `cspace_reaches_cnode` DFS shape verbatim (visited
        // bitmap over the registry + `is_live_registered_root` domain
        // boundary so a foreign root's subtree is never scanned),
        // depth-bounded at `MAX_CSPACE_WALK_DEPTH` -- the same reach a
        // nested cptr has through `resolve_dest_cnode`.
        let mut visited = [0u64; MAX_REGISTRY_CNODES / 64];
        let mut stack: heapless::Vec<(u64, u8), MAX_REGISTRY_CNODES> = heapless::Vec::new();
        let seed = (caller_root.id - 1) as usize;
        visited[seed / 64] |= 1u64 << (seed % 64);
        if stack.push((caller_root.id, 0u8)).is_err() {
            return false; // registry-bounded so unreachable -- fail closed
        }
        while let Some((cnode_id, depth)) = stack.pop() {
            let Some(cnode) = self.cnode(cnode_id) else {
                continue;
            };
            for slot_idx in 0..cnode.num_slots() {
                if let Some(cap) = cnode.get(slot_idx) {
                    // F-CLR-REV-2: the match AND the descent consult the
                    // same liveness oracle `ioport_ranges_for_root`
                    // applies -- a dead-edge Tcb+WRITE cap authorizes
                    // nothing (the zombie-grant class F-CL-1 closed for
                    // IoPorts), and a dead-edge CNode cap's subtree is
                    // not walked. `cap_edge_valid` takes `CDT.lock()`
                    // per cap and releases it, so the scan never holds
                    // CDT across the `with_tcb_mut` latch below (the
                    // ratified order is CAP_SPACE -> CDT / latch, never
                    // CDT -> latch).
                    if !self.cap_names_live_object(&cap) || !Self::cap_edge_valid(&cap) {
                        continue;
                    }
                    if cap.cap_type == CapType::Tcb && cap.has_right(CapRights::WRITE) {
                        if let Some(tcb_obj) = self.tcb(cap.object_ref) {
                            // a-tcb-corr (F-TCB-1-4): the probe revalidates
                            // the bound record's incarnation -- a recycled
                            // index's next thread never inherits the grant.
                            if let Some((thread_idx, thread_gen)) = tcb_obj.bound_thread() {
                                let bound =
                                    crate::sched::scheduler::with_tcb_mut(thread_idx, |tcb| {
                                        if tcb.generation == thread_gen {
                                            (tcb.vspace_root, tcb.vspace_generation)
                                        } else {
                                            (PhysAddr::ZERO, 0)
                                        }
                                    })
                                    .unwrap_or((PhysAddr::ZERO, 0));
                                // F-MEM-1-1 + F-MEM-REV-1-1: a bound TCB whose
                                // stored (root, generation) no longer names a
                                // live VSpace must not authorize the decode --
                                // a recycled phys would otherwise inherit the
                                // stale binding's grant. Generation-exact: the
                                // grant survives only while the SAME
                                // incarnation it was taken against is live.
                                // The kernel's own root is exempt: spawn-door
                                // threads bind against `active_pml4()` --
                                // structurally alive, never registry-tracked,
                                // and no mapping record can name it.
                                if bound.0 == target_vspace
                                    && (crate::mm::vmm::vspace_is_registered_at(
                                        target_vspace,
                                        bound.1,
                                    ) || target_vspace == crate::mm::vmm::active_pml4())
                                {
                                    return true;
                                }
                            }
                        }
                    }
                    // Descend through a CNode cap exactly as
                    // `cspace_reaches_cnode` does -- a cap naming another
                    // registered root is a domain boundary (its subtree
                    // belongs to its own CSpace), and depth is capped at
                    // the cptr-walk bound.
                    if depth < MAX_CSPACE_WALK_DEPTH as u8
                        && cap.cap_type == CapType::CNode
                    {
                        let child = cap.object_ref;
                        if child == 0 || child > MAX_REGISTRY_CNODES as u64 {
                            continue;
                        }
                        if child != caller_root.id && self.is_live_registered_root(child) {
                            continue; // domain boundary -- the subtree is not ours
                        }
                        let bit = (child - 1) as usize;
                        if visited[bit / 64] & (1u64 << (bit % 64)) != 0 {
                            continue;
                        }
                        visited[bit / 64] |= 1u64 << (bit % 64);
                        if stack.push((child, depth + 1)).is_err() {
                            return false; // unreachable (registry-sized) -- fail closed
                        }
                    }
                }
            }
        }
        false
    }

    /// a-sch-corr (F-SCH-1-2a): unlink `thread_idx` from the wait queue
    /// it is bound to -- the object `tcb.blocked_on` names -- rather than
    /// splicing by presence/position. When the binding is absent (the
    /// link was never stamped -- a torn legacy state), the full-table
    /// membership walk remains as the defensive fallback.
    fn remove_thread_from_ipc_queues(&mut self, thread_idx: usize) {
        let (blocked_on, has_links) = crate::sched::scheduler::THREADS[thread_idx]
            .lock()
            .as_ref()
            .map(|entry| {
                (
                    entry.tcb.blocked_on,
                    entry.tcb.prev_blocked.is_some() || entry.tcb.next_blocked.is_some(),
                )
            })
            .unwrap_or((None, false));
        if blocked_on.is_none() && !has_links {
            return;
        }
        match blocked_on {
            Some(crate::sched::tcb::BlockedOn::Endpoint(handle)) => {
                if let Some(endpoint) = self.endpoint_mut(handle.id) {
                    endpoint.remove_thread(thread_idx);
                }
            }
            Some(crate::sched::tcb::BlockedOn::Notification(handle)) => {
                if let Some(notification) = self.notification_mut(handle.id) {
                    notification.remove_thread(thread_idx);
                }
            }
            // Links present but unbound -- defensive full-table walk.
            None => {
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
        }
    }

    /// a-sch-corr (F-SCH-1-2a): deferred IPC-timeout purge. Applies only
    /// if the thread is STILL bound to the exact object it timed out on
    /// -- `expected` was captured at mark time -- so a purge that landed
    /// late can never unlink a fresh wait on another object. The object's
    /// own `remove_thread` re-checks the binding against its self-handle,
    /// which also dies a purge aimed at a freed-and-reused slot.
    /// sch-r1-corr (F-SCH-REV-1-6): the tuple also keys the wait
    /// INSTANCE -- `expected_seq` is the `ipc_block_seq` captured at mark
    /// time -- so a same-object re-block inside the deferral window is a
    /// fresh wait the stale purge must refuse, not a hit.
    fn purge_ipc_waiter(
        &mut self,
        thread_idx: usize,
        expected: Option<crate::sched::tcb::BlockedOn>,
        expected_seq: u64,
    ) {
        let live = crate::sched::scheduler::THREADS[thread_idx]
            .lock()
            .as_ref()
            .map(|entry| (entry.tcb.blocked_on, entry.tcb.ipc_block_seq));
        // A mark always captures the armed wait's binding; a `None`
        // expected means a torn state -- refuse rather than scan.
        let Some(expected) = expected else { return };
        // The wait must still be the SAME bound instance it timed out
        // on -- a re-bound, cleared, or same-object re-blocked wait
        // (different `ipc_block_seq`) refuses the stale purge.
        if live != Some((Some(expected), expected_seq)) {
            return;
        }
        match expected {
            crate::sched::tcb::BlockedOn::Endpoint(handle) => {
                if let Some(endpoint) = self.endpoint_mut(handle.id) {
                    endpoint.remove_thread(thread_idx);
                }
            }
            crate::sched::tcb::BlockedOn::Notification(handle) => {
                if let Some(notification) = self.notification_mut(handle.id) {
                    notification.remove_thread(thread_idx);
                }
            }
        }
    }

    // ── IPC-FASE4 — bound notifications + badge-authenticated signal ───

    /// IPC-FASE4 (ADR-IPC-FASE4, decision B.6): resolve the
    /// `SYS_TCB_BIND_NOTIFICATION` notification cptr in the CALLER's
    /// root (F-LS-6) — the binding is a delegation into the target's
    /// domain, so the cap must live in the caller's own cspace and
    /// carry the grant right: `CapType::Notification`,
    /// `READ | GRANT` rights, generation-exact live object.
    pub(crate) fn resolve_bound_notification(
        &self,
        root_id: u64,
        notif_cptr: u64,
    ) -> Result<Capability, &'static str> {
        let cap = self
            .lookup_slot_cap(root_id, notif_cptr)
            .ok_or("invalid bound notification capability pointer")?;
        if cap.cap_type != CapType::Notification {
            return Err("bound capability is not a Notification");
        }
        if !cap.has_right(CapRights::READ) || !cap.has_right(CapRights::GRANT) {
            return Err("bound notification requires READ | GRANT");
        }
        if !self.cap_usable(&cap) {
            return Err("bound notification does not name a live object");
        }
        Ok(cap)
    }

    /// IPC-FASE4 (decision B.6): install the object half of the
    /// pairing — called under the arm's `CAP_SPACE` hold alongside
    /// the `THREADS[target]` write of `tcb.bound_notification`.
    /// The 1:1 cardinality is enforced here generation-exactly: a
    /// notification already bound to a different incarnation refuses.
    pub(crate) fn bind_notification_to_tcb(
        &mut self,
        notif_id: u64,
        target_idx: usize,
        target_gen: u64,
    ) -> Result<(), &'static str> {
        let notif = self
            .notification_mut(notif_id)
            .ok_or("bound notification object is absent")?;
        if let Some((idx, bound_gen)) = notif.bound_tcb() {
            if idx != target_idx || bound_gen != target_gen {
                return Err("notification is already bound to another TCB");
            }
        }
        notif.set_bound_tcb(Some((target_idx, target_gen)));
        Ok(())
    }

    /// The unbind half — clears the object side only when the pairing
    /// still names this exact incarnation (a recycled pairing is not
    /// torn down by a stale unbind).
    pub(crate) fn unbind_notification_of_tcb(
        &mut self,
        notif_id: u64,
        target_idx: usize,
        target_gen: u64,
    ) {
        if let Some(notif) = self.notification_mut(notif_id) {
            if notif.bound_tcb() == Some((target_idx, target_gen)) {
                notif.set_bound_tcb(None);
            }
        }
    }

    /// IPC-FASE4 (decision B.11): TCB-teardown sweep — a dying/deleted
    /// thread's binding is removed from every notification's
    /// `bound_tcb` still naming this `(idx, generation)` incarnation,
    /// and the TCB side is cleared under the caller's hold. Suspend
    /// deliberately does NOT run this: the binding is TCB state that
    /// outlives a wait, per decision B.11.
    pub(crate) fn clear_bound_notification_for_thread(
        &mut self,
        thread_idx: usize,
        generation: u64,
    ) {
        for slot in self.notifications.iter_mut() {
            if let Some(notif) = slot.object.as_mut() {
                if notif.bound_tcb() == Some((thread_idx, generation)) {
                    notif.set_bound_tcb(None);
                }
            }
        }
        if let Some(ref mut entry) = *crate::sched::scheduler::THREADS[thread_idx].lock() {
            entry.tcb.bound_notification = None;
        }
    }

    /// IPC-FASE4 (decision B.11): the notification-destroy arm's
    /// pairing clear — the bound thread's `bound_notification` is
    /// cleared iff it still names THIS notification's identity and
    /// the TCB incarnation matches (a recycled pairing is left
    /// alone). Runs under the destroy hold that drains the waiters.
    pub(crate) fn clear_bound_pairing_of_notification(&mut self, notif_id: u64) {
        let bound = self
            .notification_mut(notif_id)
            .and_then(|notif| notif.bound_tcb());
        let Some((idx, bound_gen)) = bound else { return };
        if let Some(ref mut entry) = *crate::sched::scheduler::THREADS[idx].lock() {
            if entry.tcb.generation == bound_gen {
                entry.tcb.bound_notification = None;
            }
        }
    }

    /// IPC-FASE4 (decision B.7): `SYS_SIGNAL`'s delivery consult —
    /// OR `cap.badge` into the word, then run the shared legs
    /// (`signal_deliver_legs`): the bound TCB consult first (a
    /// `BlockedOnReceive` waiter on an endpoint is spliced out by the
    /// standing `remove_thread` identity machinery and takes the
    /// word), then the wait-queue pop, else the word accumulates.
    /// Everything runs under the caller's single `CAP_SPACE` hold —
    /// the bound consult, the splice, and the pop share it, so no
    /// interleaving can wedge a delivery between the legs (the F-20-7
    /// atomicity rule extended to the bound leg).
    /// `None` = the cap died between the door check and the hold —
    /// the `with_notification_mut` absent-arm convention.
    pub(crate) fn signal_notification_deliver(
        &mut self,
        cap: &Capability,
    ) -> Option<SignalDelivery> {
        if !self.cap_usable(cap) {
            return None;
        }
        let notif_id = cap.object_ref;
        {
            let notif = self.notification_mut(notif_id)?;
            // The door gated badge != 0 — the OR can never leave a
            // zero word.
            notif.word |= cap.badge;
        }
        self.signal_deliver_legs(notif_id)
    }

    /// IPC-FASE4-corr (F-IPC4-REV-2): the same legs for a kernel-internal
    /// signaler carrying a pre-authenticated word -- the IRQ drain's
    /// bind-time badge (`drain_pending_irq_deliveries`), the P37
    /// domain-fault word. The bound consult + splice + queue-pop order
    /// is shared with `signal_notification_deliver`, so an internal
    /// signal wakes a bound endpoint waiter exactly like the door.
    /// `None` = the cap died before the hold (the
    /// `with_notification_mut` absent-arm convention).
    pub(crate) fn signal_notification_word_deliver(
        &mut self,
        cap: &Capability,
        word: u64,
    ) -> Option<SignalDelivery> {
        if !self.cap_usable(cap) {
            return None;
        }
        let notif_id = cap.object_ref;
        {
            let notif = self.notification_mut(notif_id)?;
            // The bind/control doors gate a nonzero word -- the OR can
            // never leave a zero word.
            notif.word |= word;
        }
        self.signal_deliver_legs(notif_id)
    }

    /// IPC-FASE4-corr (F-IPC4-REV-2): the same legs by object id -- the
    /// P37 domain-fault leg already resolved its notification inside
    /// its own CAP_SPACE hold, so it carries no cap to re-check.
    pub(crate) fn signal_notification_word_deliver_id(
        &mut self,
        notif_id: u64,
        word: u64,
    ) -> Option<SignalDelivery> {
        {
            let notif = self.notification_mut(notif_id)?;
            notif.word |= word;
        }
        self.signal_deliver_legs(notif_id)
    }

    /// IPC-FASE4-corr (F-IPC4-REV-2): the shared delivery legs --
    /// `signal_and_consume` runs the bound consult inside the
    /// primitive now, so every signaler (the door above, the IRQ
    /// drain, the P37 leg) shares the bound-first order. The
    /// `BoundWaiter` arm re-derives the consult before the
    /// destructive unlink -- the THREADS snapshot inside
    /// `signal_and_consume` can move under a suspend/cancel mark that
    /// never takes CAP_SPACE, and `remove_thread` may only unlink a
    /// still-consultable waiter -- then `take_word` consumes the
    /// accrued word once. A refused re-consult or splice falls to
    /// the wait-queue pop, the standing fallback order.
    fn signal_deliver_legs(&mut self, notif_id: u64) -> Option<SignalDelivery> {
        match self
            .notification_mut(notif_id)?
            .signal_and_consume(0)
        {
            SignalConsume::BoundWaiter {
                thread_idx: idx,
                generation,
                endpoint,
            } => {
                // F-IPC-1: the re-consult must still validate the
                // SAME (idx, generation) pair the consult bound -- a
                // pairing that flipped or reincarnated under the hold
                // is a different bound thread.
                let live = self
                    .notification_mut(notif_id)
                    .and_then(|n| n.bound_endpoint_wait())
                    .map(|(hit_idx, hit_gen, ep)| {
                        hit_idx == idx && hit_gen == generation && ep == endpoint
                    })
                    .unwrap_or(false);
                // Bound leg (seL4 consult order): the endpoint splice
                // is the standing identity-gated unlink -- a torn queue
                // view refuses and the delivery falls to the queue
                // leg, never a forced splice.
                let removed = live
                    && self
                        .endpoint_mut(endpoint.id)
                        .map(|ep| ep.remove_thread(idx))
                        .unwrap_or(false);
                if removed {
                    let word = self
                        .notification_mut(notif_id)
                        .and_then(|n| n.take_word())
                        .unwrap_or(0);
                    if word != 0 {
                        return Some(SignalDelivery::BoundWaiter {
                            thread_idx: idx,
                            generation,
                            word,
                        });
                    }
                }
                // The bound waiter could not be spliced -- fall to the
                // wait-queue pop like the pre-existing order.
                let notif = self.notification_mut(notif_id)?;
                match notif.pop_wait() {
                    Some(peer) => {
                        let word = notif.word;
                        notif.word = 0;
                        Some(SignalDelivery::QueueWaiter {
                            thread_idx: peer.idx,
                            generation: peer.generation,
                            word,
                        })
                    }
                    None => Some(SignalDelivery::Idle),
                }
            }
            SignalConsume::QueueWaiter {
                thread_idx,
                generation,
                word,
            } => Some(SignalDelivery::QueueWaiter {
                thread_idx,
                generation,
                word,
            }),
            SignalConsume::Idle => Some(SignalDelivery::Idle),
        }
    }

    /// IPC-FASE4 (decision B.9): the RECV-entry bound consult — a
    /// pending word on the thread's bound notification is consumed
    /// before the thread ever enqueues. Generation-exact pairing
    /// consult, then `take_word`; the caller reports the signal
    /// class directly (no `ipc_notified` roundtrip — that flag is
    /// armed only by the signal-side bound wake).
    pub(crate) fn consume_bound_notification_word(
        &mut self,
        thread_idx: usize,
    ) -> Option<u64> {
        let bound = crate::sched::scheduler::THREADS[thread_idx]
            .lock()
            .as_ref()
            .and_then(|entry| entry.tcb.bound_notification)?;
        // Generation-exact: a destroyed-and-recycled notification slot
        // is not this thread's pairing — the sweep cleared it, but a
        // late consult must never take a foreign object's word.
        if !self.slot_matches_handle(CapType::Notification, bound) {
            return None;
        }
        let notif = self.notification_mut(bound.id)?;
        notif.take_word()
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
            TableId::SharedFrame => Self::slot(&self.shared_frames, id)?.parent,
        })
    }

    /// Orch4 step 1 test helper: take one DMA pin on a frame.
    #[cfg(test)]
    pub(crate) fn test_pin_frame_dma(&mut self, id: u64) {
        if let Some(f) = self.frame_object_mut(id) {
            f.dma_ref_count = f.dma_ref_count.saturating_add(1);
        }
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
            TableId::SharedFrame => {
                Self::slot_mut(&mut self.shared_frames, id).map(|s| s.parent = parent)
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

/// REV-01: the walk root arrives as the retained `Capability` -- the root
/// handle is revalidated (exact generation + live edge) inside the
/// use-side hold, so a recycled root is never walked.
pub fn lookup_cap(root: &Capability, cptr: u64) -> Option<Capability> {
    let space = CAP_SPACE.lock();
    if !space.cap_usable(root) {
        return None;
    }
    space.lookup_slot_cap(root.object_ref, cptr)
}

/// REV-01: `cap_usable` under the `CAP_SPACE` hold -- the point-of-use
/// check for caps retained outside a CNode (TCB cspace_root,
/// fault_handler, IRQ bindings).
pub fn cap_still_live(cap: &Capability) -> bool {
    CAP_SPACE.lock().cap_usable(cap)
}

/// REV-01: resolvers take the full `Capability` -- `cap_usable` requires
/// the exact `(type, id, generation)` match plus a live edge inside the
/// use-side hold. Stale/revoked caps resolve nothing.
pub fn cnode_radix_bits(cap: &Capability) -> Option<u8> {
    let space = CAP_SPACE.lock();
    if !space.cap_usable(cap) {
        return None;
    }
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

/// IPC-FASE1 / F-IPC1-REV-1 (corr): resolve the DEPOSIT OWNER's
/// bound ipc-buffer phys for the explicit-`deposit_root` arms of the
/// deposit+commit wrappers. On those arms the owner is the *current*
/// thread (the receive-path rule: the receiver deposits the popped
/// sender's caps into its own root), so the owner's binding is read
/// here -- from `THREADS[current]` under `CAP_SPACE`, before the leg's
/// `THREADS[peer]` hold -- and carried into the leg, which re-reads
/// and revalidates the declared window inside the hold. With no
/// explicit root the owner IS the peer and the leg consults
/// `tcb.ipc_buffer` instead; `owner_is_explicit` is false there and
/// this returns `None`.
fn ipc_deposit_owner_window_phys(
    owner_is_explicit: bool,
) -> Option<PhysAddr> {
    if !owner_is_explicit {
        return None;
    }
    crate::sched::scheduler::current_thread_idx()
        .and_then(|idx| {
            crate::sched::scheduler::with_tcb_mut(idx, |t| {
                t.ipc_buffer.map(|b| b.phys)
            })
            .flatten()
        })
}

pub(crate) fn remove_thread_from_ipc_queues(thread_idx: usize) {
    CAP_SPACE.lock().remove_thread_from_ipc_queues(thread_idx);
}

/// IPC-FASE4 (decision B.11): the delete-time pairing sweep — run by
/// `delete_thread` with NO scheduler locks held (CAP_SPACE ->
/// THREADS[idx] inside is the legal order). Clears both halves of the
/// bound-notification pairing for this exact incarnation.
pub(crate) fn clear_bound_notification_for_thread(thread_idx: usize, generation: u64) {
    CAP_SPACE
        .lock()
        .clear_bound_notification_for_thread(thread_idx, generation);
}

/// a-sch-corr (F-SCH-1-2a): deferred IPC-timeout purge entry point —
/// identity-gated: `expected` is the `blocked_on` captured at mark time.
/// sch-r1-corr (F-SCH-REV-1-6): `expected_seq` is the `ipc_block_seq`
/// wait instance captured at the same mark.
pub(crate) fn purge_ipc_waiter(
    thread_idx: usize,
    expected: Option<crate::sched::tcb::BlockedOn>,
    expected_seq: u64,
) {
    CAP_SPACE
        .lock()
        .purge_ipc_waiter(thread_idx, expected, expected_seq);
}

/// The TCB objects a thread is bound through -- answered as registry
/// ids, not the thread index. An object's `bound_thread_idx` names
/// only the scheduler table index it was bound to; once that index is
/// erased it is free to carry a different thread, so the death path
/// must clear bindings by object identity -- an index scan after the
/// fact cannot tell a stale binding from a fresh one.
///
/// a-i1-corr (A-I1-1): the first-hit find became a full scan -- a
/// thread may carry SEVERAL bound objects (SYS_TCB_CREATE's own bind
/// plus every probe's scratch-TCB bind: a `SYS_TCB_BIND_THREAD` leaves
/// its object bound to the last-probed index), and every survivor
/// resolves the recycled index's next thread as if it were its own.
/// `out` receives each matching object's registry id `(slot + 1)`;
/// the count returned is bounded by the registry, never by the caller.
pub(crate) fn tcb_objects_bound_to_thread(
    thread_idx: usize,
    thread_generation: u64,
    out: &mut [u64; MAX_REGISTRY_TCBS],
) -> usize {
    let space = CAP_SPACE.lock();
    let mut count = 0usize;
    for (i, slot) in space.tcbs.iter().enumerate() {
        // a-tcb-corr (F-TCB-1-4): the capture is incarnation-exact --
        // only records still naming THIS (idx, generation) pair are
        // swept; a record already re-bound to the recycled index's
        // next thread is left standing.
        if slot
            .object
            .as_ref()
            .map(|tcb| tcb.bound_thread())
            == Some(Some((thread_idx, thread_generation)))
        {
            out[count] = (i + 1) as u64;
            count += 1;
        }
    }
    count
}

/// Clear `object_ref`'s thread binding -- but only while it still names
/// `expected_idx`'s SAME incarnation: after a thread's index is erased
/// it may already carry a different thread, and an object re-bound
/// elsewhere (or to the recycled index's next occupant) is not stale
/// and must be left alone.
pub(crate) fn unbind_tcb_object_if_bound_to(
    object_ref: u64,
    expected_idx: usize,
    expected_generation: u64,
) {
    let mut space = CAP_SPACE.lock();
    if let Some(tcb) = space.tcb_mut(object_ref) {
        if tcb.bound_thread() == Some((expected_idx, expected_generation)) {
            tcb.unbind_thread();
        }
    }
}

/// a-i1-corr (A-I1-1): clear EVERY captured TCB object still bound to
/// `thread_idx`'s marked incarnation -- `delete_thread`'s post-erase
/// sweep over the set `tcb_objects_bound_to_thread` captured while the
/// thread occupied the index. Identity-scoped per object per
/// incarnation, so an object re-bound to a different index -- or to the
/// recycled index's NEXT thread -- by the time its clear lands is
/// skipped untouched.
pub(crate) fn unbind_all_tcb_objects_bound_to(
    bound_objects: &[u64],
    thread_idx: usize,
    thread_generation: u64,
) {
    for &object_ref in bound_objects {
        unbind_tcb_object_if_bound_to(object_ref, thread_idx, thread_generation);
    }
}

/// REV-01: every operation that walks a CSpace root takes the retained
/// root `Capability` -- `cap_usable` revalidates the exact live instance
/// (generation + edge) inside the operation's own `CAP_SPACE` hold, so a
/// recycled root can never be walked.
/// F-20-2: both handles are validated inside the same `CAP_SPACE` hold --
/// `cap_usable` covers generation + CDT edge, and the internal method
/// re-checks the registry slots with `slot_matches_handle` before
/// resolving anything.
pub fn retype_into_slot(
    root: &Capability,
    source_untyped: &Capability,
    dest_cptr: u64,
    object_type: CapType,
    object_size_bits: u8,
    count: usize,
) -> Result<Capability, &'static str> {
    let mut space = CAP_SPACE.lock();
    if !space.cap_usable(root) {
        return Err("CSpace root is dead or recycled");
    }
    if !space.cap_usable(source_untyped) {
        return Err("source Untyped is dead or recycled");
    }
    space.retype_into_slot(
        root.object_handle(),
        source_untyped.object_handle(),
        source_untyped.rights,
        dest_cptr,
        object_type,
        object_size_bits,
        count,
        // F-CNODE-1-1: products derive under the exact cap that
        // authorized the carve -- `cap_usable` just proved this edge live.
        (source_untyped.cdt_node, source_untyped.cdt_gen),
    )
}

pub fn copy_cap_to_cnode_slot(
    root: &Capability,
    source_cptr: u64,
    dest_cnode_cptr: u64,
    dest_slot: usize,
) -> Result<(), &'static str> {
    let mut space = CAP_SPACE.lock();
    if !space.cap_usable(root) {
        return Err("CSpace root is dead or recycled");
    }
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
    if !space.cap_usable(root) {
        return Err("CSpace root is dead or recycled");
    }
    space.mint_cap_to_cnode_slot(
        root.object_ref,
        source_cptr,
        dest_cnode_cptr,
        dest_slot,
        new_rights,
        badge,
    )
}

/// MOVE a cap between slots -- returns whether the moved cap was
/// IoPort-typed so the caller can drive the range sweep off the same
/// hold that performed the move (a-class-rrc-rev-corr, R-CLASS-RRC-REV-1-3).
pub fn move_cap_between_slots(
    root: &Capability,
    source_cptr: u64,
    dest_cnode_cptr: u64,
    dest_slot: usize,
) -> Result<bool, &'static str> {
    let mut space = CAP_SPACE.lock();
    if !space.cap_usable(root) {
        return Err("CSpace root is dead or recycled");
    }
    space.move_cap_between_slots(root.object_ref, source_cptr, dest_cnode_cptr, dest_slot)
}

/// NEW-2: does the capability system own `phys`? Locks CAP_SPACE -- the
/// caller must NOT hold PMM (CAP_SPACE → PMM is the only legal order).
pub(crate) fn cap_owns_phys(phys: crate::mm::address::PhysAddr) -> bool {
    CAP_SPACE.lock().cap_owns_phys(phys)
}

pub fn revoke_cap_in_slot(
    root: &Capability,
    target_cptr: u64,
) -> Result<(bool, usize), &'static str> {
    let mut space = CAP_SPACE.lock();
    if !space.cap_usable(root) {
        return Err("CSpace root is dead or recycled");
    }
    space.revoke_cap_in_slot(root.object_ref, target_cptr)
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
    // SAFETY: the static is written once during init before concurrent readers run.
    let boot_info = unsafe { crate::BOOT_INFO };
    if let Some(info) = boot_info {
        let regions = info.memory_map.regions();
        // A wrapping `phys + size` end would compare small -- the window
        // could false-positive inside a low region (and the add itself
        // panics debug builds). Checked end: an unrepresentable window
        // is never usable.
        let Some(window_end) = phys_addr.checked_add(size) else {
            return false;
        };
        for region in regions {
            if region.kind == veridian_shared::boot_info::MemoryRegionKind::Usable {
                // a-class2-corr (F-CLASS-2-3): `region.start +
                // region.size` is bootinfo-derived -- a corrupt map
                // whose extent wraps would compare small and admit a
                // high window. Checked end: an unrepresentable
                // region end names a malformed map -- never usable.
                let Some(region_end) = region.start.checked_add(region.size) else {
                    continue;
                };
                if phys_addr >= region.start && window_end <= region_end {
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

/// L3 3.2 (opt-in `soak-counters`): read-only Untyped carve watermarks
/// for up to 8 live Untypeds with a non-zero watermark, printed as one
/// `[SOAKUT] idx:watermark/size ...` line (no allocation).
#[cfg(feature = "soak-counters")]
pub fn soak_untyped_watermarks() -> [(usize, u64, u64); 8] {
    let space = CAP_SPACE.lock();
    let mut out = [(usize::MAX, 0u64, 0u64); 8];
    let mut n = 0;
    for (i, slot) in space.untypeds.iter().enumerate() {
        if let Some(u) = slot.object.as_ref() {
            if u.watermark != 0 && n < out.len() {
                out[n] = (i, u.watermark, u.size());
                n += 1;
            }
        }
    }
    out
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
    /// R0.5 Vm-family object frees (Phase 14 -- populated by the §9
    /// teardown pass landing in 14.4; zero until then).
    pub vcpus_freed: usize,
    pub vms_freed: usize,
    pub gmems_freed: usize,
    /// R0.6 DmaDomain object frees (Phase 18 / A3).
    pub dma_domains_freed: usize,
    /// A-D1-1 SharedFrame object frees (rank-5 residual destroy /
    /// orphan sweep).
    pub shared_frames_freed: usize,
    /// §9.6 backend-op failures quarantined and logged (the pass continues;
    /// the object is leaked visibly rather than panicking).
    pub quarantined: usize,
    /// R-19-2: untypeds whose slot was cleared but whose range did not
    /// return to the PMM (Foreign provenance, or pinned by live children
    /// once R-19-2 parentage lands). Counted as a bounded, visible leak.
    pub untypeds_pinned: usize,
    /// F-CAP-REV-1-2 (cap-r1-corr): frames whose recorded PMM free
    /// failed -- the object is retained (never cleared, retryable by a
    /// later sweep) and counted here, a bounded, visible leak instead
    /// of a silently lost range. Mirrors `untypeds_pinned`.
    pub frames_pinned: usize,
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
    /// F-CLR-REV-3: frees beyond the journal's 256-entry bound are
    /// counted here instead of dropping silently -- the same named
    /// truncation `drain_dropped` carries for the candidate vec.
    pub events_dropped: usize,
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
            shared_frames_freed: 0,
            quarantined: 0,
            untypeds_pinned: 0,
            frames_pinned: 0,
            phys_bytes_freed: 0,
            removed_ioport: false,
            events: heapless::Vec::new(),
            events_dropped: 0,
            iomems: 0,
            retained: 0,
            orphans_freed: 0,
        }
    }
}

/// R-19-3 §3.3: input to the shared reclaim pass.
struct ReclaimScope<'a> {
    /// Objects that just lost authority -- every cap in the destroyed tree
    /// for `destroy_cspace`; every cap the revoke sweep removed for
    /// `revoke_cap_in_slot`. A slice so the destroy workspace and the
    /// revoke trigger's 256-entry local share one pass.
    candidates: &'a [(CapType, ObjectHandle)],
    /// CNode ids being destroyed; empty for the revoke trigger.
    tree: &'a heapless::Vec<u64, 64>,
    /// R26-M: sever foreign CDT edges naming the destroyed root itself.
    /// Set on the domain-death paths (process exit, spawn rollback): the
    /// domain is gone whether or not teardown completes, so a live edge
    /// to its root is dead authority and must die with it rather than
    /// trip the Phase-4 refuse.  Clear on the strict destroy entry -- a
    /// caller that can still be told "quiesce/handle it first" keeps the
    /// fail-closed `root CNode still referenced` contract.
    sever_inbound_root_edges: bool,
    /// EXP-REVOKE-CDT (F-EXP-REV-1): the CNode the cascade sweeps must
    /// never enqueue as a reclaim candidate. `Some` on the revoke
    /// trigger (the caller's root -- the revoked subtree's authority is
    /// dead but the running thread still lives under the root); `None`
    /// for the destroy trigger where the root's own teardown is Phase
    /// 4's business. `CspaceRoot` pin is the second mechanism either
    /// way.
    sweep_exempt_root: Option<u64>,
}

/// R-19-3 §3.7: why an unreferenced object is still not reclaimable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PinReason {
    /// Frame/IoMem still DMA-mapped into a domain (`dma_ref_count > 0`).
    DmaRefCount,
    /// IPC-FASE1: a live TCB holds this frame as its bound IPC buffer
    /// (`any_ipc_buffer_binding` -- the binding itself is the pin).
    IpcBuffer,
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
    /// TCB lifecycle is scheduler-owned -- never cap-reclaimed.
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
    /// Registry slots walked this call (occupied or not) -- the budget
    /// consumption the drain's revolution bound accounts.
    pub visited: usize,
    /// Items that remain live deferred work: non-domain pin retentions,
    /// refused enqueues, failed frees -- exactly the set that re-marked
    /// `ORPHAN_STATE` during this call.
    pub retained: usize,
}

/// Destroy a CSpace by root CNode id: walk the whole CNode tree (the root
/// plus any CNode caps it contains), revoke every capability's CDT node,
/// clear the slots, free every typed object that has no remaining
/// reference in ANY cnode, and return physical memory to the PMM:
/// each freed untyped's whole range (retyped children live inside it and
/// are NEVER freed separately -- no double reclaim), plus frames not
/// covered by a freed untyped range.
///
impl CapabilitySpace {
    /// CAP_SPACE is held across the walk and the frees (bounded: candidates
    /// <= tree slots; the no-reference scan is registry-wide but read-only).
    /// Fail-closed: unknown root, or a TCB object still installed in the
    /// scheduler, refuses the destroy (A3 owns thread teardown ordering).
    ///
    /// R-19-3 §3.3: this trigger only builds the `ReclaimScope`; the reclaim
    /// work itself lives in `reclaim_pass`, shared with the revoke trigger.
    pub(crate) fn destroy_cspace(
        &mut self,
        root_cnode_id: u64,
    ) -> Result<DestroyCspaceReport, &'static str> {
        self.destroy_cspace_with(root_cnode_id, false)
    }

    /// R26-M: domain-death destroy -- same pipeline as `destroy_cspace`,
    /// but Phase 2b additionally severs foreign edges naming the
    /// destroyed root.  Exit and spawn rollback cannot be refused out of
    /// tearing the domain down (a refused `SYS_PROCESS_EXIT` leaves the
    /// thread with no live cspace and no way to die cleanly), so the
    /// Phase-4 refuse is reserved for entries where refusal is
    /// meaningful.
    pub(crate) fn destroy_cspace_on_exit(
        &mut self,
        root_cnode_id: u64,
    ) -> Result<DestroyCspaceReport, &'static str> {
        let report = self.destroy_cspace_with(root_cnode_id, true)?;
        // Reclamation step 1: domain death may have freed the last child
        // of a sub-Untyped (CAP_SPACE held; pure arithmetic).
        self.rewind_childless_sub_untypeds();
        Ok(report)
    }

    /// Reclamation step 1 (docs/design/2026-12-14-reclamacao-untyped.md):
    /// reset the watermark of every SUB-Untyped (slot parent is
    /// `ParentRef::Untyped`) that has no live child left. Root / boot /
    /// foreign Untypeds carry `ParentRef::None` and are never touched.
    /// Safety is the authoritative `has_live_child_with_parent` scan: a
    /// child object, a cap (its object is registered), a still-mapped or
    /// DMA/IPC-pinned frame (`free_frame_object` retains the slot while a
    /// translation survives) or a nested sub-Untyped all keep the slot
    /// occupied, so the range is never rewound under a live user. Frames
    /// re-carved afterwards are scrubbed by the F-UR-1 carve scrub.
    /// Returns how many Untypeds were rewound. Caller holds `CAP_SPACE`.
    pub(crate) fn rewind_childless_sub_untypeds(&mut self) -> usize {
        let mut rewound = 0usize;
        for idx in 0..self.untypeds.len() {
            let slot = &self.untypeds[idx];
            let Some(ut) = slot.object.as_ref() else {
                continue;
            };
            if ut.watermark == 0 || !matches!(slot.parent, ParentRef::Untyped { .. }) {
                continue;
            }
            let me = ParentRef::Untyped {
                index: (idx + 1) as u16,
                generation: slot.generation,
            };
            if self.has_live_child_with_parent(me) {
                continue;
            }
            if let Some(ut) = self.untypeds[idx].object.as_mut() {
                ut.rewind();
                rewound += 1;
            }
        }
        rewound
    }

    fn destroy_cspace_with(
        &mut self,
        root_cnode_id: u64,
        sever_inbound_root_edges: bool,
    ) -> Result<DestroyCspaceReport, &'static str> {
        let space = self;
        if space.cnode(root_cnode_id).is_none() {
            return Err("unknown root CNode");
        }

        // Phase 1: collect the CNode tree (root + CNode caps found inside),
        // bounded by the registry size.
        // w25-cap-destroy (F-CAP-1 / F-CAP-2): two gates join the enqueue
        // rule, both matching predicates the kernel already applies
        // elsewhere:
        //   - a cap naming ANOTHER domain's live registered root is a
        //     domain boundary, not a branch of this tree -- the same
        //     `child != root_id` rule `cspace_reaches_cnode` applies
        //     (F-24.8a-2). Enqueued once, that foreign root's own slots
        //     were wiped in Phase 2b, dropping its self-cap and letting
        //     Phase 3 free the still-registered object.
        //   - only a live cap steers the traversal -- the cptr
        //     resolver's generation+edge check verbatim (REV-01 /
        //     `lookup_slot_cap`). A stale-generation or edge-revoked
        //     CNode cap names nothing: its corpse is swept by Phase 2b
        //     and the object is re-derived by the free-time generation
        //     predicates, never descended into here. Descending through
        //     a dead edge could reach a recycled slot's live occupant --
        //     another innocent domain's interior.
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
                        && space.cap_usable(&cap)
                        && (cap.object_ref == root_cnode_id
                            || !space.is_live_registered_root(cap.object_ref))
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
        // R-19-3: candidates carry the full `ObjectHandle` -- generation is
        // re-checked per cap inside the reference predicates.
        // REV-06: dedup is the full identity triple -- two generations of
        // one slot are distinct candidates, never merged.
        // F-30-06-1 (31.8): the table is the shared `DESTROY_CANDIDATES`
        // workspace sized past the whole registry population -- the
        // 256-entry predecessor refused real bulk-window teardowns.
        // Still fail-closed on true overflow.
        let mut candidates = DESTROY_CANDIDATES.lock();
        candidates.clear();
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
            candidates: &candidates[..],
            tree: &tree,
            sever_inbound_root_edges,
            sweep_exempt_root: None,
        })?;

        // R-19-3 §3.7: bounded orphan sweep at the tail of a successful
        // destroy -- the backstop that makes every other path
        // best-effort-safe. Cursor-based, O(budget); the dedicated drain
        // point lands in 19.9.
        let orphans = space.orphan_sweep(ORPHAN_SWEEP_BUDGET);
        report.orphans_freed = orphans.freed;

        Ok(report)
    }

    /// R-19-3 §3.3: one reclaim pass, two triggers. The phases keep their
    /// pre-19.8 order and meaning -- zero-mutation preflights → park gate →
    /// (destroy only) revoke+sweep → ranked free → (destroy only) root free.
    ///
    /// Trigger semantics differ in failure handling only (§3.4):
    ///
    /// - `tree` non-empty (destroy): preflights are fail-closed with zero
    ///   mutation -- a live caller exists to be told "quiesce/park first".
    /// - `tree` empty (revoke): Phase A authority removal already happened
    ///   unconditionally; nothing in Phase B may fail. An object that is
    ///   not teardown-eligible is *retained* (counted), never an error.
    fn reclaim_pass(&mut self, scope: ReclaimScope<'_>) -> Result<DestroyCspaceReport, &'static str> {
        let space = self;
        let destroying = !scope.tree.is_empty();
        let mut report = DestroyCspaceReport::empty();

        // 19.13 test seam (REV-09): inject an internal Phase-B error to
        // prove the revoke-mode interface never maps `Err` to clean
        // success -- the caller folds it into retained + orphan work.
        #[cfg(test)]
        if !destroying && TEST_RECLAIM_PASS_ERR.swap(false, Ordering::AcqRel) {
            return Err("injected Phase-B error");
        }

        // Phase 1: zero-mutation preflights -- destroy trigger only.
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
        // defers the WHOLE reclaim (§3.11.3) -- every candidate is retained
        // and the orphan sweep retries it later.
        let latched = match space.park_preflight(scope.candidates) {
            Ok(latched) => latched,
            Err(err) => {
                if destroying {
                    return Err(err);
                }
                report.retained += scope.candidates.len();
                // REV-03: the whole deferred pass is generic orphan work --
                // the next drain point must retry it.
                mark_orphan_work();
                return Ok(report);
            }
        };

        // Worklist: (cap_type, handle).  Ruling 8 (amended): EVERY
        // candidate passes `reclaim_pins` at free time on EVERY trigger --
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
        // R0.8 §4 / Phase 24.5c: claims the sweeps touch -- every
        // (device, generation) that lost a bound cap -- plus the subset
        // whose `BROKER_FACING` anchor died.
        let mut released: heapless::Vec<(DeviceId, u32), { ownership::MAX_DEVICE_BINDINGS }> =
            heapless::Vec::new();
        let mut anchor_dead: heapless::Vec<(DeviceId, u32), { ownership::MAX_DEVICE_BINDINGS }> =
            heapless::Vec::new();
        if destroying {
            let mut cdt = CDT.lock();
            for &id in scope.tree.iter() {
                let Some(cnode) = space.cnode_mut(id) else {
                    continue;
                };
                let slots = cnode.num_slots();
                for i in 0..slots {
                    if let Some(cap) = cnode.remove(i) {
                        Self::note_swept_cap(&cap, &mut released, &mut anchor_dead);
                        // a-class-rrc-rev-corr (R-CLASS-RRC-REV-1-5): an
                        // IoPort cap retired from the destroyed tree's own
                        // slots drives the range sweep too -- the foreign-
                        // corpse pass below only sees caps minted
                        // OUTSIDE the tree.
                        if cap.cap_type == CapType::IoPort {
                            report.removed_ioport = true;
                        }
                        if Self::cap_edge_valid_with(&cap, &cdt) {
                            cdt.revoke(cap.cdt_node);
                        }
                    }
                }
            }
            // R0.8 §4.2 driver-death coupling (Phase 24.5c): the destroyed
            // root may be a claim's OwningRoot -- its delivered set just
            // died with the tree. "Driver death removes the claim anchor
            // and all installed descendants": the `BROKER_FACING` anchor
            // lives in the caller's root outside this tree (the broker's
            // handle on the claim), so the claim's surviving bound edges
            // must be revoked here -- the total sweep below collects their
            // corpses and drops their bindings uniformly.
            if let Some(&root_id) = scope.tree.first() {
                if let Some(root_gen) = space.registry_live_generation(CapType::CNode, root_id) {
                    let packed_root = pack_owner_root(root_id, root_gen);
                    for (device, claim_gen) in ownership::live_claims_of(packed_root) {
                        for (node, edge_gen) in ownership::claim_binding_keys(&device, claim_gen) {
                            if cdt.is_valid_at(node, edge_gen) {
                                cdt.revoke(node);
                            }
                        }
                    }
                    // R26-M: on the domain-death entries, sever foreign
                    // edges that name the destroyed root itself.  The
                    // tree revoke above kills the domain's own edges and
                    // the claim revoke kills the claim's bound edges,
                    // but neither reaches a cap minted into ANOTHER
                    // CSpace naming this root -- e.g. the spawner's
                    // bookkeeping cap (`retype_cnode_into` at the
                    // manifest's `cnode_slot`), whose edge hangs off the
                    // spawner's own derivation node outside this tree.
                    // A live edge to a dead domain's root is dead
                    // authority; leaving it would keep
                    // `object_referenced(root)` true and the Phase-4
                    // refuse would strand the domain half-torn-down.
                    // The total sweep below collects the corpses (and any
                    // CDT descendants) through `note_swept_cap` like every
                    // other severed cap.
                    if scope.sever_inbound_root_edges {
                        for cnode_slot in space.cnodes.iter() {
                            let Some(cnode) = cnode_slot.object.as_ref() else {
                                continue;
                            };
                            let slots = cnode.num_slots();
                            for i in 0..slots {
                                let Some(cap) = cnode.get(i) else {
                                    continue;
                                };
                                if cap.cap_type == CapType::CNode
                                    && cap.object_ref == root_id
                                    && space.cap_names_live_object(&cap)
                                    && cap.cdt_node != CDT_NODE_NONE
                                    && Self::cap_edge_valid_with(&cap, &cdt)
                                {
                                    cdt.revoke(cap.cdt_node);
                                }
                            }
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
                            Self::note_swept_cap(&cap, &mut released, &mut anchor_dead);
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
                            // Valid caps in foreign CSpaces are left in
                            // place; only corpses are swept.
                            // Funnel parity (F-CAP-1-12): the reinserted
                            // cap just proved its edge live -- the
                            // invariants it was funneled under still
                            // hold.
                            let _ = cnode.insert(i, cap);
                        }
                    }
                }
            }
            drop(cdt);
        }

        // Phase 3: ranked free pass (A-19-2).
        // R0.6 §3.1: Vcpu(1) → Vm(2) → DmaDomain(3) → GuestMemory(4) → residual(5) → Untyped(6).
        // Untyped moves to the terminal rank so children are freed before the
        // parent range is returned to the PMM (§2.5). Residual rank 5 covers
        // CNode, Endpoint, Notification, Frame and IoMem.
        let destroy_root = scope.tree.first().copied();
        // EXP-REVOKE-CDT (F-EXP-REV-1): freeing a CNode drains its
        // contents inside `free_residual_object`; a drained cap's
        // foreign descendants are fresh corpses the dead-edge sweep
        // re-discovers as the next round's candidates. Iterate the
        // ranked pass + sweep to a bounded fixpoint -- seL4-lineage
        // deep revocation where A's subtree contains CNodes whose
        // caps name objects outside the initial corpse set.
        let mut cascade_round = 0usize;
        let mut drained: heapless::Vec<(CapType, ObjectHandle), 512> = heapless::Vec::new();
        loop {
            for rank in 1u8..=6u8 {
                for &(cap_type, handle) in worklist.iter() {
                    let obj_id = handle.id;
                    let cap_rank = CapabilitySpace::teardown_rank(cap_type);
                    if cap_rank != Some(rank) && !(rank == 5 && cap_rank.is_none()) {
                        continue;
                    }
                    // §3.7 / REV-06 / REV-04 / ruling 8 ordering -- uniform for
                    // EVERY candidate on EVERY trigger (the `pin_check`
                    // asymmetry is gone; REV-05):
                    //   1. generation-authoritative identity -- a stale handle is
                    //      a no-op, never a touch of the recycled occupant;
                    //   2. surviving valid cap -- still authorized, never pinned,
                    //      never enqueued (a non-last cap's object is untouched);
                    //   3. pin enumeration -- RETAIN semantics on all triggers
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
                        // NEW-1: a still-referenced candidate survives -- the
                        // dying latches the park gate set must be released or
                        // every SYS_VCPU_RUN/PAUSE bricks with VcpuDying.
                        // Vcpu: its own latch. Vm: every vcpu in its table --
                        // one non-last Vm revoke must not brick the VM's
                        // whole vCPU set.
                        match cap_type {
                            CapType::Vcpu => {
                                if let Some(vcpu) = space.vcpu_object_mut(obj_id) {
                                    vcpu.latch.lock().dying = false;
                                    vcpu.dying_mirror.store(false, core::sync::atomic::Ordering::Release);
                                }
                            }
                            CapType::Vm => space.unlatch_vm_vcpus(obj_id),
                            _ => {}
                        }
                        continue;
                    }
                    if let Some(pin) = space.reclaim_pins(cap_type, handle) {
                        // A retained vCPU must not keep the dying latch the
                        // park gate set -- it stays alive and runnable. A
                        // retained Vm's parked vCPUs are the same case.
                        match cap_type {
                            CapType::Vcpu => {
                                if let Some(vcpu) = space.vcpu_object_mut(obj_id) {
                                    vcpu.latch.lock().dying = false;
                                    vcpu.dying_mirror.store(false, core::sync::atomic::Ordering::Release);
                                }
                            }
                            CapType::Vm => space.unlatch_vm_vcpus(obj_id),
                            _ => {}
                        }
                        // §3.5: a domain that fails A-16-5 eligibility is
                        // queued for the deferred kernel quiesce -- the drain
                        // runs the §3.2 sequence outside this pass.
                        // `VcpuInFlight` and other pins stay retained-only:
                        // they are retried by the orphan sweep, not the
                        // quiesce queue (different nature -- the queue exists
                        // for the drain's quiesce work).
                        if pin == PinReason::DomainNotEligible {
                            let _ = enqueue_pending_reclaim(handle, pin);
                        }
                        if pin == PinReason::UntypedChildren {
                            report.untypeds_pinned += 1;
                        }
                        // REV-03: a non-domain retention is deferred orphan
                        // work -- flag it for the next drain's sweep. The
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
                            // REV-06: the owner match is generation-exact -- a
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
                            // referenced→unlatch path -- no arm-level copy.
                            if !space.free_vcpu(handle, &mut report, 1) {
                                report.retained += 1;
                                mark_orphan_work();
                            }
                        }
                        CapType::Vm => {
                            // NEW-1: the generic referenced-skip above owns the
                            // referenced→unlatch-table path -- no arm-level copy.
                            // REV-09: a refused helper is retained Phase-B
                            // work -- counted and flagged, never silent.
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
                        CapType::SharedFrame => {
                            if space.object_referenced_valid(CapType::SharedFrame, handle) {
                                continue;
                            }
                            if !space.free_sharedframe(handle, &mut report) {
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
                            if !space.free_residual_object(
                                cap_type,
                                handle,
                                &mut report,
                                &mut drained,
                            ) {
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
                            if !space.free_residual_object(
                                cap_type,
                                handle,
                                &mut report,
                                &mut drained,
                            ) {
                                report.retained += 1;
                                mark_orphan_work();
                            }
                        }
                        CapType::Tcb => {
                            if !space.free_residual_object(
                                cap_type,
                                handle,
                                &mut report,
                                &mut drained,
                            ) {
                                report.retained += 1;
                                mark_orphan_work();
                            }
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

            // F-EXP-REV-1 cascade sweep: caps CNode frees just drained
            // left foreign children dead -- remove them, bank their
            // claims/handoff-latch hygiene + IoPort flag, and re-run
            // the ranked pass on what they named. The sweep-exempt
            // root (revoke trigger's caller root) is excluded so the
            // running thread's own CNode is never queued for free.
            let mut more: heapless::Vec<(CapType, ObjectHandle), 512> = heapless::Vec::new();
            {
                let cdt = CDT.lock();
                for cnode_slot in space.cnodes.iter_mut() {
                    let Some(cnode) = cnode_slot.object.as_mut() else {
                        continue;
                    };
                    for i in 0..cnode.num_slots() {
                        let Some(slot_cap) = cnode.get(i) else {
                            continue;
                        };
                        if slot_cap.cdt_node == CDT_NODE_NONE
                            || cdt.is_valid_at(slot_cap.cdt_node, slot_cap.cdt_gen)
                        {
                            continue;
                        }
                        cnode.remove(i);
                        Self::note_swept_cap(&slot_cap, &mut released, &mut anchor_dead);
                        if slot_cap.cap_type == CapType::IoPort {
                            report.removed_ioport = true;
                        }
                        if slot_cap.cap_type == CapType::CNode
                            && scope.sweep_exempt_root == Some(slot_cap.object_ref)
                        {
                            continue;
                        }
                        if more
                            .push((
                                slot_cap.cap_type,
                                ObjectHandle {
                                    id: slot_cap.object_ref,
                                    generation: slot_cap.object_gen,
                                },
                            ))
                            .is_err()
                        {
                            report.retained += 1;
                            mark_orphan_work();
                        }
                    }
                }
            }
            // Drained contents merge: every cap `free_residual_object`
            // deleted from a freed CNode is a fresh candidate (the
            // exempt-root rule applies to candidate selection, not the
            // delete).
            for &(t, h) in drained.iter() {
                if t == CapType::CNode && scope.sweep_exempt_root == Some(h.id) {
                    continue;
                }
                if more.push((t, h)).is_err() {
                    report.retained += 1;
                    mark_orphan_work();
                }
            }
            drained.clear();
            if more.is_empty() {
                break;
            }
            cascade_round += 1;
            if cascade_round > REVOKE_CASCADE_ROUNDS {
                report.retained += more.len();
                mark_orphan_work();
                break;
            }
            worklist = more;
        }

        // Phase 4 (destroy trigger): free the root CNode (its self-cap was
        // cleared in phase 2b). REV-06: generation-exact -- a stale root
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
                // Stale root handle: the slot is already gone or recycled --
                // no-op, not an error.
            } else {
                // B-3: no path after `park_preflight` may return without
                // releasing any held vCPU dying latches.
                space.release_preflight_latches(&latched);
                return Err("root CNode still referenced after teardown");
            }
        }

        // R0.8 §4 (Phase 24.5c): resolve the claims whose caps the sweep
        // legs removed. Runs after the ranked frees so a domain that
        // completed teardown in this pass already reads as confirmed
        // containment evidence. F-EXP-REV-1: unconditional -- the cascade
        // sweep feeds `released`/`anchor_dead` on the revoke trigger too.
        space.resolve_swept_claims(&released, &anchor_dead);

        Ok(report)
    }

    /// §9.3/A-19-2 residual-rank free: drop the registry object and count
    /// it (rank 5). Used by the reclaim pass and the orphan sweep.
    /// REV-06: generation-authoritative -- a stale handle is a no-op and
    /// never clears the recycled occupant.
    fn free_residual_object(
        &mut self,
        cap_type: CapType,
        handle: ObjectHandle,
        report: &mut DestroyCspaceReport,
        // F-EXP-REV-1: drained CNode contents -- each deleted cap's
        // (type, handle) is a next-round reclaim candidate. Callers
        // without a cascade (the orphan sweep) pass a scratch vec and
        // re-derive the newly-orphaned objects themselves.
        drained: &mut heapless::Vec<(CapType, ObjectHandle), 512>,
    ) -> bool {
        if !self.slot_matches_handle(cap_type, handle) {
            return false;
        }
        let slot_idx = (handle.id - 1) as usize;
        match cap_type {
            CapType::CNode => {
                // EXP-REVOKE-CDT (F-EXP-REV-1): a freed CNode's contents
                // are deleted caps -- each carries claim bindings and
                // possibly a handoff latch, and a CDT edge. Drain them
                // here: a cap that dies inside a dead CNode is invisible
                // to the dead-edge sweeps that only see LIVE cnodes.
                // The edge is seL4-delete, NOT revoke: it is freed only
                // when childless -- an edge with live children stays as
                // their parent anchor, so a foreign mint of a content
                // cap survives the container's death.
                if let Some(cnode) = self.cnodes[slot_idx].object.take() {
                    let mut drain_dropped = 0usize;
                    let mut released: heapless::Vec<
                        (DeviceId, u32),
                        { ownership::MAX_DEVICE_BINDINGS },
                    > = heapless::Vec::new();
                    let mut anchor_dead: heapless::Vec<
                        (DeviceId, u32),
                        { ownership::MAX_DEVICE_BINDINGS },
                    > = heapless::Vec::new();
                    {
                        let mut cdt = CDT.lock();
                        for i in 0..cnode.num_slots() {
                            let Some(cap) = cnode.get(i) else {
                                continue;
                            };
                            Self::note_swept_cap(&cap, &mut released, &mut anchor_dead);
                            if cap.cap_type == CapType::IoPort {
                                report.removed_ioport = true;
                            }
                            if cap.cdt_node != CDT_NODE_NONE
                                && Self::cap_edge_valid_with(&cap, &cdt)
                            {
                                if cdt.has_live_children(cap.cdt_node) {
                                    // Delete is not revoke: the
                                    // edge's live children keep their
                                    // parent anchor -- the node is
                                    // tombstoned (dead to cap lookups,
                                    // reclaimed by the phantom
                                    // collapse when its last child
                                    // dies), never freed while
                                    // children anchor on it.
                                    cdt.mark_deleted(cap.cdt_node);
                                } else {
                                    cdt.revoke(cap.cdt_node);
                                }
                            }
                            // The deleted cap names a reclaim
                            // candidate: when it was the object's last
                            // cap, the object joins this cascade.
                            // F-CL-6: a push that fails at the 512 bound
                            // is deferred work, never silent -- counted
                            // in `drain_dropped` and folded into
                            // `report.retained` below (the orphan sweep
                            // still refinds every dropped candidate).
                            if drained
                                .push((
                                    cap.cap_type,
                                    ObjectHandle {
                                        id: cap.object_ref,
                                        generation: cap.object_gen,
                                    },
                                ))
                                .is_err()
                            {
                                drain_dropped += 1;
                            }
                        }
                    }
                    if drain_dropped != 0 {
                        report.retained += drain_dropped;
                        mark_orphan_work();
                        crate::serial_println!(
                            "[RECLAIM] CNode drain truncated {drain_dropped} reclaim candidates at the 512-cap bound"
                        );
                    }
                    self.resolve_swept_claims(&released, &anchor_dead);
                    report.cnodes += 1;
                }
            }
            CapType::Tcb => {
                // A3: the object is ordinary residue once no thread is
                // bound -- `reclaim_pins` retains the bound/live case.
                self.tcbs[slot_idx].object = None;
                report.tcbs += 1;
            }
            CapType::Endpoint => {
                // F-20-6 drain-and-fail: every queued waiter is popped
                // and woken with the typed destroyed error -- the object
                // must never leave a permanent lost wakeup behind.
                // `unblock_thread` takes only CORE_QUEUES/THREADS, which
                // rank below CAP_SPACE in the established order.
                if let Some(mut ep) = self.endpoints[slot_idx].object.take() {
                    while let Some(peer) = ep.pop_send() {
                        crate::sched::scheduler::wake_with_object_destroyed(
                            peer.idx,
                            peer.generation,
                        );
                    }
                    while let Some(peer) = ep.pop_recv() {
                        crate::sched::scheduler::wake_with_object_destroyed(
                            peer.idx,
                            peer.generation,
                        );
                    }
                }
                report.endpoints += 1;
            }
            CapType::Notification => {
                if let Some(mut notif) = self.notifications[slot_idx].object.take() {
                    // IPC-FASE4 (decision B.11): clear the bound
                    // pairing's TCB half before the drain — the
                    // pairing's object side dies with the take; a
                    // generation-matched TCB loses its binding rather
                    // than keeping a handle to a dead object. The TCB
                    // incarnations the drain wakes are different state
                    // (wait queue entries), disjoint from `bound_tcb`.
                    if let Some((bidx, bgen)) = notif.bound_tcb() {
                        if let Some(ref mut entry) =
                            *crate::sched::scheduler::THREADS[bidx].lock()
                        {
                            if entry.tcb.generation == bgen {
                                entry.tcb.bound_notification = None;
                            }
                        }
                    }
                    while let Some(peer) = notif.pop_wait() {
                        crate::sched::scheduler::wake_with_object_destroyed(
                            peer.idx,
                            peer.generation,
                        );
                    }
                }
                report.notifications += 1;
            }
            _ => return false,
        }
        if report.events.push((cap_type, handle.id, 5)).is_err() {
            report.events_dropped += 1;
        }
        true
    }

    /// A-19-2 terminal rank: free one `Untyped` object. R-19-2 §2.4
    /// clause 3: a live child names this untyped → the slot stays
    /// occupied (`untypeds_pinned`), the range is not freed. Otherwise the
    /// slot is cleared and a `PmmOwned` range returns to the PMM at its
    /// recorded order; `Foreign` provenance counts as a bounded, visible
    /// leak.
    /// REV-06: generation-authoritative -- a stale handle is a no-op.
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
        // F-CAP-1-6: the PMM free runs before the slot clears -- a failed
        // free retains the object (a bounded, visible leak) instead of
        // losing the range record and mislabeling the loss.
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
                    return false;
                }
            }
            UntypedProvenance::Foreign => {
                report.untypeds_pinned += 1;
            }
        }
        self.untypeds[slot_idx].object = None;
        report.untypeds += 1;
        if report.events.push((CapType::Untyped, obj_id, 6)).is_err() {
            report.events_dropped += 1;
        }
        true
    }

    /// A-19-2 residual rank: free one `Frame`/`IoMem` registry object.
    /// A frame with DMA references stays; a `ParentRef::None` object with
    /// a recorded `pmm_order` returns its range to the PMM (carved objects
    /// are owned by their parent untyped).
    /// REV-06: generation-authoritative -- a stale handle is a no-op.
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

        // REV-02 / ruling 9 -- unmap-then-free: every recorded translation
        // is torn down BEFORE the slot clears; a translation that cannot
        // be removed retains the frame (never free under a live PTE/EPT
        // entry -- fail-closed).
        if !self.unmap_frame_translations(handle) {
            return false;
        }

        // IPC-FASE1: an IPC-buffer binding pins its frame -- the
        // binding itself is the pin (the scan runs only on the
        // reclaim path under `CAP_SPACE`, THREADS[i] order preserved).
        let has_dma_ref = self
            .frames
            .get(slot_idx)
            .and_then(|f| f.object.as_ref())
            .map_or(false, |frame| {
                frame.dma_ref_count > 0
                    || crate::sched::scheduler::any_ipc_buffer_binding(obj_id)
            });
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
        // F-CAP-REV-1-2 (cap-r1-corr): the PMM free runs before the
        // slot clears -- a failed free retains the object (a bounded,
        // visible leak counted `frames_pinned`) instead of losing the
        // range record and reporting a clean free. Mirrors
        // `free_untyped_object` (F-CAP-1-6).
        match parent {
            ParentRef::Untyped { .. } => {
                // Carved from an untyped: the parent owns the range.
            }
            ParentRef::None => {
                if let Some(order) = pmm_order {
                    if crate::mm::pmm::PMM.lock().free(phys, order as usize).is_ok() {
                        report.phys_bytes_freed += len;
                    } else {
                        report.frames_pinned += 1;
                        return false;
                    }
                }
            }
        }
        self.frames[slot_idx].object = None;
        if cap_type == CapType::Frame {
            report.frames += 1;
        } else {
            report.iomems += 1;
        }
        if report.events.push((cap_type, obj_id, 5)).is_err() {
            report.events_dropped += 1;
        }
        true
    }

    /// REV-02 / ruling 9 -- the frame cannot die while a live VSpace or
    /// GuestMemory still translates it. Before the slot clears:
    ///
    /// a) every recorded user-VSpace mapping is unmapped from its owning
    ///    address space (`unmap_page` removes the PTE and issues the
    ///    ACKNOWLEDGED cross-CPU shootdown via
    ///    `flush_vspace_invalidations_batched` -- IPI + per-CPU ACK +
    ///    fail-closed timeout; the VSpace half of G-19-2 is implemented,
    ///    corrected 20.2). A record whose VSpace owner is DESTROYED --
    ///    the page tables were reclaimed by `destroy_vspace`, proven by
    ///    the C2-N1 tombstone -- is stale bookkeeping and is dropped. A
    ///    record whose owner was NEVER REGISTERED is different: the
    ///    lifecycle is unproven (registry-full at creation, or a path
    ///    that does not register), the page tables may still be live and
    ///    still translating this frame -- the frame RETAINS (fail-closed
    ///    deferral) rather than touching the tables or freeing the page.
    ///    `NotMapped` likewise means the translation is already absent.
    ///    A physical mismatch or a failed shootdown RETAINS the frame:
    ///    it is never freed under a live or unproven translation. The
    ///    GuestMemory half -- EPT/NPT invalidation -- remains
    ///    hardware-gated as G-19-2b (INVEPT/ASID machinery does not
    ///    exist in software).
    ///
    /// b) every GuestMemory mapping whose `frame_ref` names this slot is
    ///    unmapped in its owning gmem. A dead gmem is not scanned -- its
    ///    mappings die with the object; the reverse direction (a frame
    ///    must not die while a *live* gmem translates it) is the only
    ///    hazard.
    ///
    /// Returns false -- retain -- if a live translation could not be
    /// removed.
    fn unmap_frame_translations(&mut self, handle: ObjectHandle) -> bool {
        let obj_id = handle.id;
        let Some(frame) = self.frame_object(obj_id) else {
            return false;
        };
        let phys_base = frame.phys_base();
        let frame_size_bits = frame.size_bits();
        let mut pending: heapless::Vec<FrameMapping, MAX_MAPPINGS> = heapless::Vec::new();
        for opt in frame.mappings().iter() {
            if let Some(m) = opt {
                if pending.push(*m).is_err() {
                    return false;
                }
            }
        }
        for &m in pending.iter() {
            // F-MEM-REV-1-1: generation-exact -- a stale record salted with
            // a dead incarnation classifies Destroyed and is dropped
            // without unmapping, even when the phys recycled into a NEW
            // live VSpace the record never described.
            match crate::mm::vmm::vspace_registration_state_at(
                m.vspace_root,
                m.vspace_generation,
            ) {
                crate::mm::vmm::VSpaceRegistration::Destroyed => {
                    // Dead owner -- the page tables died with it; the
                    // record is stale bookkeeping, dropped without an
                    // unmap.
                    if let Some(frame) = self.frame_object_mut(obj_id) {
                        frame.remove_mapping_exact(m);
                    }
                    continue;
                }
                crate::mm::vmm::VSpaceRegistration::NeverRegistered => {
                    // C2-N1: unproven lifecycle -- the tables may be live
                    // and still translating this frame. Do not walk them
                    // and do not free the page: retain (fail-closed).
                    // The deferral resolves only if `destroy_vspace`
                    // later runs on the root (it tombstones it and
                    // reclaims the leaves itself); a never-registered
                    // VSpace that is never destroyed keeps the frame
                    // retained -- a bounded leak, never an unsafe free.
                    return false;
                }
                crate::mm::vmm::VSpaceRegistration::Registered => {}
            }
            let mut vmm = crate::mm::vmm::PageTableManager::new_for_process(m.vspace_root);
            // F-20-4: a shootdown-pending record has its PTE already
            // cleared by the original unmap -- `translate` can never prove
            // the stale remote TLB entry is gone. Re-drive the
            // acknowledged shootdown for the recorded vaddr instead of
            // falling into the stale-bookkeeping arm: ACK ⇒ the stale
            // entry is proven gone and the record drops; timeout ⇒ the
            // frame stays retained (bounded retry across reclaim passes;
            // a permanently wedged CPU keeps the frame -- the R0.1D
            // bounded contract, fail-closed).
            // The contract holds only when the leaf is no longer ours --
            // a record whose leaf still translates to THIS frame was
            // marked pending by an in-place re-flag (`*_protect`), not
            // an unmap, so it falls through to the phys-match unmap
            // path like any live record (corr F-W3SP-REV-1: an ACK here
            // must never drop the record under a live translation).
            if m.shootdown_pending
                && vmm.translate(crate::mm::address::VirtAddr::new(m.user_vaddr))
                    != Some(phys_base)
            {
                match crate::mm::vmm::PageTableManager::retry_vspace_shootdown(
                    m.vspace_root,
                    crate::mm::address::VirtAddr::new(m.user_vaddr),
                ) {
                    Ok(()) => {
                        if let Some(frame) = self.frame_object_mut(obj_id) {
                            frame.remove_mapping_exact(m);
                        }
                        continue;
                    }
                    Err(_) => return false,
                }
            }
            // C2-N2: translate before unmap -- a stale record naming a
            // live VSpace whose PML4 phys was recycled must not remove a
            // translation belonging to the NEW owner of that root. Only
            // a PTE that currently maps THIS frame's page is ours to
            // clear; anything else means the record no longer describes
            // reality and is dropped without touching the tables.
            match vmm.translate(crate::mm::address::VirtAddr::new(m.user_vaddr)) {
                Some(p) if p == phys_base => match vmm
                    .unmap_page(crate::mm::address::VirtAddr::new(m.user_vaddr))
                {
                    Ok(_) | Err(crate::mm::vmm::UnmapError::NotMapped) => {
                        if let Some(frame) = self.frame_object_mut(obj_id) {
                            frame.remove_mapping_exact(m);
                        }
                    }
                    Err(crate::mm::vmm::UnmapError::ShootdownFailed(..)) => {
                        // R0.1D + F-20-4: the PTE is cleared but the
                        // shootdown is unproven -- mark the record pending
                        // so the NEXT pass re-drives the shootdown rather
                        // than dropping it on translate→None. The frame
                        // must not be reused while a stale translation
                        // may persist.
                        if let Some(frame) = self.frame_object_mut(obj_id) {
                            frame.mark_mapping_pending(m.vspace_root, m.user_vaddr);
                        }
                        return false;
                    }
                },
                _ => {
                    // None (PTE absent) or Some(other) (rebound to a
                    // different page): stale bookkeeping only.
                    if let Some(frame) = self.frame_object_mut(obj_id) {
                        frame.remove_mapping_exact(m);
                    }
                }
            }
        }
        // (b) GuestMemory translations backed by this frame's page.
        // A-30-2 (DQ-30-5(a)) interval-compact consult: a dying frame's
        // `phys_base` inside an interval's hpa run ⇒ that page is the
        // translated backing at `gpa = gpa_base + (phys − hpa_base)`.
        // Frame objects ↔ physical pages are bijective under the
        // allocator's disjoint carve, so the map-time hpa snapshot is
        // the identity -- post-map window-slot mutation cannot forge it.
        let phys = phys_base.as_u64();
        let frame_end = phys + (1u64 << frame_size_bits);
        for gmem_slot in self.gmems.iter_mut() {
            let Some(gmem) = gmem_slot.object.as_mut() else {
                continue;
            };
            // Every interval overlapping the frame's WHOLE extent, not
            // just its base page: a 2 MiB frame's tail can sit in
            // intervals that never cover `phys` itself, and each
            // overlapping leaf must clear (m-G-1 -- a granule-12
            // interval over the tail would otherwise leave its
            // translations live past the frame's death).
            let mut ivs: heapless::Vec<vm::GmemMapping, { vm::MAX_GMEM_MAPPINGS }> =
                heapless::Vec::new();
            for iv in gmem.mappings.iter() {
                if iv.hpa_base < frame_end && phys < iv.hpa_end() {
                    if ivs.push(*iv).is_err() {
                        return false;
                    }
                }
            }
            for iv in ivs.iter() {
                // Unmap each leaf of the overlap -- `unmap_4k` clears at
                // the interval's leaf granularity, so one consult per
                // leaf; interior splits/adjacent-frame leaves keep the
                // gpa↔hpa relation of the snapshot.
                let leaf_len = 1u64 << iv.granule_bits;
                let ov_lo = phys.max(iv.hpa_base);
                let ov_hi = frame_end.min(iv.hpa_end());
                let mut off = ((ov_lo - iv.hpa_base) / leaf_len) * leaf_len;
                while iv.hpa_base + off < ov_hi {
                    let gpa = iv.gpa_base + off;
                    if gmem.unmap_4k(gpa).is_err() {
                        return false;
                    }
                    off += leaf_len;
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
    /// REV-06: generation-authoritative -- a stale handle names a dead
    /// instance; no pin question exists for it (callers gate the actual
    /// free on `slot_matches_handle` regardless).
    pub(crate) fn reclaim_pins(&self, cap_type: CapType, handle: ObjectHandle) -> Option<PinReason> {
        if !self.slot_matches_handle(cap_type, handle) {
            return None;
        }
        let obj_id = handle.id;
        match cap_type {
            // A3: the scheduler owns a *bound* TCB's lifecycle -- the pin
            // survives only while the object names a live thread. An
            // unbound shell (thread deleted or reaped, or retype-only)
            // is ordinary cap-reclaim residue -- 28.7/DQ-28-4 makes the
            // failed-spawn orphan reachable this way.
            CapType::Tcb => {
                // a-tcb-corr (F-TCB-1-4): the pin survives only while
                // the bound record's incarnation is still live -- a
                // recycled index's next occupant is not its thread.
                let bound_live = self
                    .tcb(obj_id)
                    .and_then(|tcb| tcb.bound_thread())
                    .map(|(idx, bound_gen)| {
                        crate::sched::scheduler::with_tcb_mut(idx, |tcb| {
                            tcb.generation == bound_gen
                        })
                        .unwrap_or(false)
                    })
                    .unwrap_or(false);
                bound_live.then_some(PinReason::SchedulerManaged)
            }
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
                // its vcpu_table -- `free_vm` would detach them.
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
                // owns it (`vm.gmem_id`), not only by capabilities -- an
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
                if frame.dma_ref_count > 0 {
                    return Some(PinReason::DmaRefCount);
                }
                crate::sched::scheduler::any_ipc_buffer_binding(obj_id)
                    .then_some(PinReason::IpcBuffer)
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
                // is live even when no capability names it -- the TCB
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
            CapType::CNode | CapType::Endpoint | CapType::Notification | CapType::Tcb => {
                // F-EXP-REV-1: the drain's deleted caps orphan the
                // objects they named -- the sweep's continued registry
                // scan refinds them as orphans; flag the deferred work.
                let mut drained: heapless::Vec<(CapType, ObjectHandle), 512> = heapless::Vec::new();
                let freed = self.free_residual_object(cap_type, handle, report, &mut drained);
                if !drained.is_empty() {
                    mark_orphan_work();
                }
                freed
            }
            CapType::Frame | CapType::IoMem => self.free_frame_object(cap_type, handle, report),
            CapType::Untyped => self.free_untyped_object(handle, report),
            CapType::SharedFrame => self.free_sharedframe(handle, report),
            _ => false,
        }
    }

    /// R-19-3 §3.7: map a flat cursor position to the occupied registry
    /// slot it names, with the slot's live generation. Frame and IoMem
    /// share the `frames` table -- the slot is classified by whether its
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
        probe!(shared_frames, CapType::SharedFrame);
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

    /// R-19-3 §3.7: bounded orphan sweep -- reclaims registry objects that
    /// lost their last valid capability without a reclaim trigger seeing
    /// them (F-4 alloc-then-fail, F-7 IoMem residual, pinned untypeds).
    ///
    /// Walks `budget` registry slots per call from a persistent wrapping
    /// cursor, so cost per invocation is O(budget), not O(registry). For
    /// each occupied slot the sweep requires ALL of: no live cap names the
    /// object (generation-exact `object_referenced`), no `reclaim_pins`
    /// pin -- then frees it through the same helpers the ranked pass uses.
    /// Runs from the destroy path for now; the dedicated drain point is
    /// 19.9.
    pub(crate) fn orphan_sweep(&mut self, budget: usize) -> OrphanReport {
        let mut report = OrphanReport::default();
        let mut inner = DestroyCspaceReport::empty();
        // F-L4-RECLAIM-1 (evidence only): entry trace. Unconditional so a
        // sweep call count of ZERO is distinguishable from "called but found
        // nothing" -- that distinction is the whole guard-vs-defect question.
        let seq = ORPHAN_SWEEP_SEQ.fetch_add(1, Ordering::AcqRel) + 1;
        crate::serial_println!(
            "[RECLAIM] sweep-enter seq={} pending={}",
            seq,
            ORPHAN_STATE.load(Ordering::Acquire) & 1
        );
        let mut pos = self.orphan_cursor;
        let mut visited = 0usize;
        // A budget above the registry size covers every slot exactly once --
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
                    // joins the deferred queue -- the sweep and the pass
                    // feed it alike. A refused enqueue is live deferred
                    // work (the flag was set inside the enqueue).
                    PinReason::DomainNotEligible => {
                        if enqueue_pending_reclaim(handle, pin)
                            == EnqueueOutcome::CapacityRefused
                        {
                            report.retained += 1;
                        }
                    }
                    // SchedulerManaged is owned by the scheduler -- never
                    // cap-reclaim work, so it does not flag orphan work.
                    PinReason::SchedulerManaged => {}
                    // REV-03: any other retention is deferred orphan
                    // work -- the flag stays visible for the next drain.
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
                // REV-03/REV-09: a refused free is live deferred work --
                // flagged and counted so a clean revolution is honest.
                mark_orphan_work();
                report.retained += 1;
            }
        }
        self.orphan_cursor = pos;
        report.visited = visited;
        // F-L4-RECLAIM-1 (evidence only): print the sweep's outcome so the
        // deferral/drain story is readable from one boot. Only calls that
        // did something print, so an idle registry stays silent. `pending`
        // is the ORPHAN_STATE pending bit read AFTER this sweep: a line that
        // freed or retained work with pending=0 is the drain completing on
        // that pass.
        {
            if report.scanned != 0
                && (report.freed != 0 || report.retained != 0 || report.pinned != 0)
            {
                crate::serial_println!(
                    "[RECLAIM] sweep seq={} scanned={} freed={} pinned={} retained={} pending={}",
                    seq,
                    report.scanned,
                    report.freed,
                    report.pinned,
                    report.retained,
                    ORPHAN_STATE.load(Ordering::Acquire) & 1
                );
            }
        }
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
        let probe = crate::sched::scheduler::with_tcb_mut(idx, |tcb| {
            (
                tcb.vspace_root == own_vspace,
                tcb.cspace_root.as_ref().map(|cap| cap.object_ref) == Some(own_cspace),
                tcb.generation,
            )
        });
        let shares = probe
            .map(|(vs_match, cs_match, _)| vs_match || cs_match)
            .unwrap_or(false);
        // a-tcb-corr (F-TCB-1-4): the delete is incarnation-exact -- the
        // probe's generation must still own the slot inside the
        // authoritative hold.
        let probed_gen = probe.map(|(_, _, probed_generation)| probed_generation);
        if shares && crate::sched::scheduler::delete_thread(idx, probed_gen).is_err() {
            sibling_running = true;
        }
    }
    if sibling_running {
        Err("sibling still running")
    } else {
        Ok(())
    }
}

/// Global `destroy_cspace` wrapper -- used by `SYS_PROCESS_EXIT` and the A2
/// bringup self-test.
/// REV-01: destroying a CSpace requires the retained root `Capability` --
/// `cap_usable` revalidates the exact live instance inside the destroy's
/// own hold, so a stale/recycled root id can never tear down the wrong
/// CNode.
/// R26-M: this is a domain-death entry -- `destroy_cspace_on_exit` severs
/// foreign edges naming the root, since a dead domain's teardown cannot
/// refuse on a handle minted into another CSpace.
pub fn destroy_cspace(root: &Capability) -> Result<DestroyCspaceReport, &'static str> {
    let mut space = CAP_SPACE.lock();
    if !space.cap_usable(root) {
        return Err("CSpace root is dead or recycled");
    }
    space.destroy_cspace_on_exit(root.object_ref)
}

/// REV-01: handle-only destroy entry for kernel-owned roots (spawn
/// bookkeeping retains an `ObjectHandle`, not a cap). Generation-exact
/// inside the hold -- a recycled slot is never torn down.
/// R26-M: spawn rollback is a domain-death teardown too -- the spawner's
/// own bookkeeping cap (`cnode_slot`) is the inbound edge it severs.
pub fn destroy_cspace_handle(root: ObjectHandle) -> Result<DestroyCspaceReport, &'static str> {
    let mut space = CAP_SPACE.lock();
    if !space.slot_matches_handle(CapType::CNode, root) {
        return Err("CSpace root is dead or recycled");
    }
    space.destroy_cspace_on_exit(root.id)
}

/// §9.8.3 scope: Vm-family and DmaDomain object types.  These object
/// types are CDT-scoped: a free must count only valid, non-revoked
/// capability references.
const fn is_cdt_scoped_object(cap_type: CapType) -> bool {
    matches!(
        cap_type,
        CapType::Vm
            | CapType::Vcpu
            | CapType::GuestMemory
            | CapType::DmaDomain
            | CapType::SharedFrame
    )
}

impl CapabilitySpace {
    /// REV-06: authoritative identity -- the registry slot holds exactly the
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
            Some(TableId::SharedFrame) => matches(&self.shared_frames, handle),
            None => false,
        }
    }

    /// REV-06: the authoritative handle for the live instance at `id`
    /// (occupied slots only). Used to upgrade a bare id -- e.g. the destroy
    /// path's root CNode -- into the generation-exact form the reclaim
    /// machinery consumes.
    fn live_handle(&self, cap_type: CapType, id: u64) -> Option<ObjectHandle> {
        let generation = self.registry_live_generation(cap_type, id)?;
        Some(ObjectHandle { id, generation })
    }

    /// F-20-2 test hook: the live generation-exact handle for `id`, so
    /// host fixtures can drive the `ObjectHandle`-gated entry points.
    #[cfg(test)]
    pub(crate) fn test_live_handle(&self, cap_type: CapType, id: u64) -> Option<ObjectHandle> {
        self.live_handle(cap_type, id)
    }

    /// True when any cnode in the registry still holds a *live* capability
    /// of the given type referencing `handle` (read-only registry scan).
    /// R-19-1: the check is the full identity triple (table, index,
    /// generation) plus `cap_edge_valid`, so dead caps can no longer keep
    /// an object pinned. REV-06: a stale handle can never be "referenced" --
    /// a live cap always names the current generation.
    pub(crate) fn object_referenced(&self, cap_type: CapType, handle: ObjectHandle) -> bool {
        if !self.slot_matches_handle(cap_type, handle) {
            return false;
        }
        let cdt = CDT.lock();
        for slot in self.cnodes.iter() {
            let Some(cnode) = slot.object.as_ref() else {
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
        let cdt = CDT.lock();
        for slot in self.cnodes.iter() {
            let Some(cnode) = slot.object.as_ref() else {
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
            || self.shared_frames.iter().any(|s| s.has_parent(parent))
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
                v.dying_mirror.store(false, core::sync::atomic::Ordering::Release);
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
    /// REV-06: a stale candidate is skipped -- it names a dead instance and
    /// must never refuse a pass on the recycled occupant's account.
    fn park_preflight(
        &mut self,
        candidates: &[(CapType, ObjectHandle)],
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
                vcpu.dying_mirror.store(true, core::sync::atomic::Ordering::Release);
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
            vcpu.dying_mirror.store(true, core::sync::atomic::Ordering::Release);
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
    /// quarantine rule: the object entry STAYS in the registry -- a
    /// visible, bounded leak -- because freeing a vCPU whose VMCS/VMCB may
    /// still be current is the UAF shape this protocol exists to prevent.
    ///
    /// Returns `true` when the object was freed or was already absent;
    /// `false` when it was kept live (quarantined).
    /// REV-06: generation-authoritative -- a stale handle is a no-op.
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
        let (vm_id, table_slot, was_entered) = if let Some(vcpu) = self.vcpu_object_mut(vcpu_id) {
            (vcpu.vm_id, vcpu.table_slot, vcpu.ever_entered)
        } else {
            crate::serial_println!("[TEARDOWN] vCPU {} not found in registry", vcpu_id);
            report.quarantined += 1;
            return true;
        };

        if let Some(vcpu) = self.vcpu_object_mut(vcpu_id) {
            // §9.4 precondition: `detach` requires the dying latch.  The
            // reclaim pass's park gate sets it; the orphan sweep's pin
            // check already established `Parked` with no runner -- set it
            // here so both paths share this helper.
            vcpu.latch.lock().dying = true;
            vcpu.dying_mirror.store(true, core::sync::atomic::Ordering::Release);
            if let Err(reason) = vcpu.detach() {
                crate::serial_println!("[TEARDOWN] vCPU {} quarantined: {}", vcpu_id, reason);
                report.quarantined += 1;
                // §9.6 failure rule: the object stays -- registry entry and
                // owner table slot both remain, so the live state is not
                // freed out from under a possibly-current CPU.
                return false;
            }
        }

        // Clear the owning Vm's table slot if the Vm is still in the registry.
        if let Some(vm) = self.vm_object_mut(vm_id) {
            if vm.vcpu_table.get(table_slot) == Some(&Some(vcpu_id)) {
                vm.vcpu_table[table_slot] = None;
                    #[cfg(feature = "guest-apic-bus")]
                    {
                        let mut bus = vm.guest_apic.lock();
                        bus.populated &= !(1 << table_slot);
                        bus.reset_target(table_slot);
                    }
            }
            // F-VR-5 (corr-w25-vcpu-lifecycle-order): the inject
            // designation cells key on `table_slot`, not the vCPU
            // identity, so a slot reuse inherits them -- scrub the
            // dead slot's designate and drain a pending latch
            // committed to it (the `reset_delivery_epoch` scrub,
            // narrowed to the dying slot). A `pending_dest` left
            // naming a dead slot both mis-delivers to the slot's
            // next occupant and wedges the shared latch into
            // `InjectOccupied` until `SYS_VM_RESET`.
            let _ = vm.irq_injection.inject_dest.compare_exchange(
                table_slot as u8,
                crate::vm::INJECT_DEST_NONE,
                Ordering::AcqRel,
                Ordering::Acquire,
            );
            if vm.irq_injection.pending_dest == Some(table_slot) {
                vm.irq_injection.pending_dest = None;
                vm.irq_injection.pending_vector = None;
            }
        }

        self.vcpus[(vcpu_id - 1) as usize].object = None;
        report.vcpus_freed += 1;
        // §9 evidence (30.6): a never-entered vCPU frees silently on the
        // SVM path -- this line is the serial record that detach ran and
        // `ever_entered` stayed false (currency untouched).
        crate::serial_println!(
            "[TEARDOWN] vCPU {} freed ever_entered={}",
            vcpu_id,
            was_entered
        );
        if report.events.push((CapType::Vcpu, vcpu_id, rank)).is_err() {
            report.events_dropped += 1;
        }
        true
    }

    /// §9.3/§9.6: free one `Vm` object.  Detaches every occupied vCPU entry
    /// in its `vcpu_table` (same per-entry code path as rank-1), copies the
    /// run-CPU history to its `GuestMemory`, then drops the `Vm`.  If any
    /// table entry survives detach (quarantined), the `Vm`'s §9.6
    /// obligation is not complete -- the `Vm` itself is kept in the
    /// registry so the live child's owner link stays auditable.
    /// REV-06: generation-authoritative -- a stale handle is a no-op.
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
        // rank). REV-06: children upgrade through `live_handle` -- a stale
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
        // §9.5 evidence (30.6): the run-CPU history at free time -- empty
        // on the TCG refusal leg since no entry ever succeeded.
        crate::serial_println!(
            "[TEARDOWN] Vm {} freed run_cpu_mask={:#x}",
            vm_id,
            run_cpu_mask
        );
        if report.events.push((CapType::Vm, vm_id, 2)).is_err() {
            report.events_dropped += 1;
        }
        true
    }

    /// §9.5: free one `GuestMemory` object.  Issues the guest-TLB flush
    /// (or the recorded broadcast simplification) using the accumulated
    /// run-CPU history, then drops the object.  On flush failure the
    /// object stays in the registry -- a retired root with unflushed
    /// translations must not be freed into reuse (§9.5/§9.6).
    /// REV-06: generation-authoritative -- a stale handle is a no-op.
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
            // §9.5 evidence (30.6): print the accumulated flush set
            // BEFORE the backend attempt so the record exists even on
            // the host-gated (SVM quarantine) path.
            crate::serial_println!(
                "[TEARDOWN] GuestMemory {} flush_cpu_mask={:#x}",
                gmem_id,
                run_cpu_mask
            );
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
                }
            }
        }

        self.gmems[(gmem_id - 1) as usize].object = None;
        report.gmems_freed += 1;
        if report.events.push((CapType::GuestMemory, gmem_id, 4)).is_err() {
            report.events_dropped += 1;
        }
        true
    }

    /// R0.6 §3.3/§9.6: free one `DmaDomain` object.  Unmaps every recorded
    /// IOVA mapping (releasing the frame DMA reference count), then drops
    /// the object.  The preflight already ensures the domain is `Quiesced` or
    /// `Quarantined` with `containment_confirmed`; if that somehow changed,
    /// the object is quarantined rather than freed.
    /// REV-06: generation-authoritative -- a stale handle is a no-op.
    fn free_dma_domain(&mut self, handle: ObjectHandle, report: &mut DestroyCspaceReport) -> bool {
        if !self.slot_matches_handle(CapType::DmaDomain, handle) {
            return false;
        }
        let domain_id = handle.id;
        let Some(domain) = self.dma_domain_object(domain_id) else {
            crate::serial_println!("[TEARDOWN] DmaDomain {} not found in registry", domain_id);
            report.quarantined += 1;
            return true;
        };
        // R0.8 §4.3 (Phase 24.5c): the claim this domain was created under
        // -- its free is the late containment confirmation a parked
        // `Indeterminate` revoke waits on.
        let claim_binding = domain.claim_binding;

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
                Self::dma_ref_dec(frame, "free_dma_domain");
            } else {
                crate::serial_println!(
                    "[TEARDOWN] DmaDomain {} mapping frame {} missing -- ref dec skipped",
                    domain_id,
                    mapping.frame_ref
                );
            }
        }

        // §3.3 step 2/3/4: IOTLB flush, device-table removal, page-table
        // root free are behind the `iommu-program` gate.  With the pure-
        // software implementation, the object record is the authoritative
        // teardown record, so the object can be dropped.
        #[cfg(test)]
        if TEST_FREE_HELPER_FAIL.swap(false, Ordering::AcqRel) {
            // 19.13 REV-09 seam: a backend refusal at the last step of a
            // Phase-B free -- the caller must count it retained.
            return false;
        }
        self.dma_domains[(domain_id - 1) as usize].object = None;
        // REV-07: the slot's queue entry dies with the object -- no stale
        // generation may linger to be drained later.
        purge_pending_reclaim(domain_id);
        report.dma_domains_freed += 1;
        if report.events.push((CapType::DmaDomain, domain_id, 3)).is_err() {
            report.events_dropped += 1;
        }
        // R0.8 §4.3 (Phase 24.5c): reaching free means this domain
        // completed a containment-confirming teardown -- the late
        // confirmation a claim parked `Indeterminate` on it waits for.
        if let Some((device, claim_gen)) = claim_binding {
            self.recheck_indeterminate_claim(&device, claim_gen);
        }
        true
    }

    /// R0.6 §3.2 destroy preflight: a `DmaDomain` object that will be freed
    /// by this `destroy_cspace` (no valid cap outside the destroyed tree)
    /// must be `Quiesced`, or `Quarantined` with `containment_confirmed`.
    /// Returns `Err` with **zero mutation** if any domain is not teardown-
    /// eligible (R-16-1 / A-16-5).
    /// REV-06: a stale candidate is skipped -- it names a dead instance.
    fn dma_domain_teardown_preflight(
        &self,
        candidates: &[(CapType, ObjectHandle)],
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
    /// the given type referencing `handle`. REV-06: generation-exact -- a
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
/// range returns exactly once -- the retyped frame inside it is never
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
    // frame from it into slot 2. F-20-2: the wrapper takes the source
    // Capability whole -- it `cap_usable`s it inside the hold.
    let ut_cap = {
        let space = CAP_SPACE.lock();
        space
            .cnode(root_id)
            .and_then(|c| c.get(ROOT_UNTYPED_SLOT))
    };
    let Some(ut_cap) = ut_cap else {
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
