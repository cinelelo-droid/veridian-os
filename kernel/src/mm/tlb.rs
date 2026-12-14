//! Acknowledged, serialized x86_64 TLB shootdowns.
//!
//! The coordinator is intentionally single-request.  It never exposes a
//! mutable request to an IPI handler: request fields are atomics, publication
//! is Release, the handler observes it with Acquire, and acknowledgments use
//! AcqRel.  Each CPU also publishes the CR3 it is executing and the CR3 it is
//! about to install.  Targeting the union closes the assembly fast-switch
//! window without relying on a scheduler or VSpace-registry lock in an IPI
//! critical path.

use crate::mm::address::{PhysAddr, VirtAddr};
use crate::mm::tlb_protocol::{ShootdownOperation, ShootdownState};
use crate::mm::tlb_targets::{MAX_TRACKED_CPUS, TRACKED_CPU_MASK};
use crate::sched::tcb::ThreadState;
#[cfg(any(feature = "r01d-tlb-ack", feature = "bringup-self-tests"))]
use core::sync::atomic::AtomicBool;
use core::sync::atomic::{AtomicU64, AtomicU8, Ordering};

/// There are four scheduler queues.  Do not widen this through the TLB path.
pub const MAX_ONLINE_TLB_CPUS: usize = 4;
pub const ONLINE_TLB_CPU_MASK: u64 = (1u64 << MAX_ONLINE_TLB_CPUS) - 1;
const TLB_IPI_VECTOR: u32 = 251;
const TLB_ACK_SPIN_LIMIT: usize = 2_000_000;

/// Mask of active CPUs (represented as bits).
#[derive(Debug)]
pub struct CpuMask(pub AtomicU64);

impl CpuMask {
    pub const fn new(val: u64) -> Self {
        Self(AtomicU64::new(val))
    }
    pub fn set(&self, cpu: usize) {
        // Reject out-of-range bits to avoid undefined `u64` shift
        // (D10/D14: `1u64 << cpu` is UB when `cpu >= 64`).
        if cpu < 64 {
            self.0.fetch_or(1u64 << cpu, Ordering::SeqCst);
        }
    }
    pub fn clear(&self, cpu: usize) {
        if cpu < 64 {
            self.0.fetch_and(!(1u64 << cpu), Ordering::SeqCst);
        }
    }
    pub fn load(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

/// CR3 currently executing on each CPU.
pub static ACTIVE_VSPACES: [AtomicU64; MAX_TRACKED_CPUS] = [
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
];

/// CR3 announced immediately before a context switch writes CR3.  It remains
/// visible until the destination is committed as active, so a concurrent
/// shootdown cannot omit a CPU in the transition window.
static PENDING_VSPACES: [AtomicU64; MAX_TRACKED_CPUS] = [
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
];

/// CPUs which completed AP initialization and can receive the TLB IPI.
pub static ONLINE_TLB_CPUS: AtomicU64 = AtomicU64::new(0);

/// F-TLB-5: CPUs that missed a shootdown ack deadline. `mark_tlb_cpu_offline`
/// clears the bit in `ONLINE_TLB_CPUS` (the send mask immediately stops
/// targeting the CPU) and records it here so the eviction stays observable.
static QUARANTINED_TLB_CPUS: AtomicU64 = AtomicU64::new(0);

/// F-TLB-2: publication sequence lock. `drive_shootdown` bumps it odd while
/// it writes the request fields and even once `Published` lands, so a handler
/// that observes an odd or moved sequence knows its (state, id, mask) triple
/// straddled a republish and must not ack a torn pair into a successor's mask.
static PUBLISH_SEQ: AtomicU64 = AtomicU64::new(0);

/// F-TLB-5: TSC-cycle budget for the remote-ack wait -- the wedged-CPU bound
/// is a wall-clock duration, not a machine-speed spin count. Roughly
/// 150-250 ms at common TSC rates; comfortably longer than any healthy AP's
/// interrupt-off window so a busy target is never falsely quarantined.
const TLB_ACK_DEADLINE_TSC: u64 = 500_000_000;

/// F-TLB-7: armed deferred stale-mark slots. A completed vspace shootdown
/// records `pml4 | 1` here instead of sweeping MAX_THREADS TCB locks under
/// the caller's `PAGE_TABLE_EDIT_LOCK`; `drain_stale_sweeps` runs the marks
/// from the vspace publish paths and `stale_sweep_pending_for` closes the
/// arm..drain dispatch window. The ring is sized well past the number of
/// concurrently completable shootdowns (bounded by the online CPU count and
/// drained on every publish); a wrap can only drop a mark after a run of
/// back-to-back flushes with no intervening publish anywhere -- unreachable
/// under normal scheduling where every dispatch publishes.
const STALE_SWEEP_SLOTS: usize = 8;
static PENDING_STALE_SWEEPS: [AtomicU64; STALE_SWEEP_SLOTS] = {
    const ZERO: AtomicU64 = AtomicU64::new(0);
    [ZERO; STALE_SWEEP_SLOTS]
};
static PENDING_STALE_CURSOR: AtomicU64 = AtomicU64::new(0);
static PENDING_STALE_COUNT: AtomicU64 = AtomicU64::new(0);
/// Ninth deferred root when the eight ring slots are armed with distinct
/// vspaces. Same `pml4 | 1` encoding as the ring; drained outside
/// `PAGE_TABLE_EDIT_LOCK` like the ring slots.
static PENDING_STALE_OVERFLOW: AtomicU64 = AtomicU64::new(0);
/// Sticky when ring and overflow are both full with distinct roots and a
/// further shootdown arrives -- the lost root is recovered by sweeping every
/// inactive thread from `drain_stale_sweeps`, never from the arm site.
static PENDING_STALE_SATURATED: AtomicU64 = AtomicU64::new(0);

/// Current online scheduler-CPU bitmask (bit i = fixed index i is online).
/// This is also the migration-target gate: a CPU whose bit is clear has no
/// stack, no queue ownership, and no reachable APIC.
#[inline]
pub fn online_cpus_mask() -> u64 {
    ONLINE_TLB_CPUS.load(Ordering::Acquire)
}

/// Local APIC Base Address.
pub const LAPIC_BASE: u64 = 0xFEE00000;

/// Result used by the VMM to keep reclaim strictly after completion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TlbShootdownError {
    UnsupportedCpu,
    TimedOut {
        id: u64,
        target_mask: u64,
        acknowledged_mask: u64,
    },
}

/// Serializes initiators only.  IPI handlers never take this lock.
/// orch4-smprace: a would-be initiator spins here at IF=0 while the
/// holder waits for ITS ack -- the spin services the request.
static TLB_COORDINATOR: ShootdownServicingMutex<()> = ShootdownServicingMutex::new(());

/// orch4-smprace: spin-relax that services a pending TLB shootdown.
///
/// Every syscall runs at IF=0 (FMASK), so a CPU spinning on a lock cannot
/// take the shootdown IPI. Initiators hold `TLB_COORDINATOR`,
/// `PAGE_TABLE_EDIT_LOCK` and (map/unmap doors) `CAP_SPACE` across the
/// ack wait; a target spinning on one of those with IF=0 never acks, the
/// initiator times out, the map is rolled back (`stack map: page table
/// OOM`, `[TLB] map shootdown failed`), and the target is quarantined out
/// of `ONLINE_TLB_CPUS` -- which is also the scheduler's online mask.
/// With user threads of one VSpace running on two CPUs this is reached on
/// ordinary boot traffic. Locks held across the ack wait therefore relax
/// through the IPI handler's own body: lock-free, idempotent (a later
/// delivery of the real IPI finds its id acked or superseded), and exactly
/// what the IPI would have run had IF been 1 at this point.
pub struct ShootdownServicingRelax;

impl spin::RelaxStrategy for ShootdownServicingRelax {
    #[inline(always)]
    fn relax() {
        service_shootdown_while_spinning();
        core::hint::spin_loop();
    }
}

/// A spin mutex whose contended wait services pending shootdowns.
pub type ShootdownServicingMutex<T> = spin::mutex::Mutex<T, ShootdownServicingRelax>;

/// Run the shootdown handler body from a spin-wait when a request is live
/// and this CPU has a logical identity (no early-boot or unregistered CPU
/// ever reaches the handler from here).
#[inline]
pub fn service_shootdown_while_spinning() {
    let state = REQUEST_STATE.load(Ordering::Acquire);
    if state != ShootdownState::Published as u8
        && state != ShootdownState::IpisSent as u8
        && state != ShootdownState::WaitingForAcks as u8
    {
        return;
    }
    #[cfg(feature = "r02b-i1-logical-topology")]
    if current_logical_cpu_id().is_err() {
        return;
    }
    handle_tlb_shootdown_ipi();
}
static NEXT_SHOOTDOWN_ID: AtomicU64 = AtomicU64::new(0);
static REQUEST_ID: AtomicU64 = AtomicU64::new(0);
static REQUEST_VSPACE: AtomicU64 = AtomicU64::new(0);
static REQUEST_GENERATION: AtomicU64 = AtomicU64::new(0);
static REQUEST_VIRTUAL_ADDRESS: AtomicU64 = AtomicU64::new(0);
static REQUEST_PAGE_COUNT: AtomicU64 = AtomicU64::new(0);
static REQUEST_INITIATOR: AtomicU64 = AtomicU64::new(0);
static REQUEST_TARGET_MASK: AtomicU64 = AtomicU64::new(0);
static REQUEST_OPERATION: AtomicU8 = AtomicU8::new(0);
static ACKNOWLEDGED_MASK: AtomicU64 = AtomicU64::new(0);
/// Identity of the request the current ACKNOWLEDGED_MASK bits were set
/// for. A handler delayed past a previous request's timeout must not be
/// able to satisfy a NEW request's mask: completion additionally requires
/// this to equal the current request id; otherwise the coordinator keeps
/// waiting and eventually times out fail-closed.
static ACK_FOR_ID: AtomicU64 = AtomicU64::new(0);
static REQUEST_STATE: AtomicU8 = AtomicU8::new(ShootdownState::Idle as u8);
#[cfg(feature = "r01e-tcb-pf-diagnostic")]
static R01E_TLB_HANDLER_STAGE: [AtomicU8; MAX_ONLINE_TLB_CPUS] = [
    const { AtomicU8::new(0) },
    const { AtomicU8::new(0) },
    const { AtomicU8::new(0) },
    const { AtomicU8::new(0) },
];

#[cfg(feature = "r01d-tlb-ack")]
const R01D_TEST_VA: u64 = 0xFFFF_FF00_4000_0000;
#[cfg(feature = "r01d-tlb-ack")]
const R01D_CONCURRENT_BSP_VA: u64 = R01D_TEST_VA + 0x2000;
#[cfg(feature = "r01d-tlb-ack")]
const R01D_CONCURRENT_AP3_VA: u64 = R01D_TEST_VA + 0x3000;
#[cfg(feature = "r01d-tlb-ack")]
const R01D_FILL: u64 = 1;
#[cfg(feature = "r01d-tlb-ack")]
const R01D_VERIFY: u64 = 2;
#[cfg(feature = "r01d-tlb-ack")]
const R01D_DUPLICATE: u64 = 3;
#[cfg(feature = "r01d-tlb-ack")]
static R01D_TEST_PHASE: AtomicU64 = AtomicU64::new(0);
#[cfg(feature = "r01d-tlb-ack")]
static R01D_TEST_EXPECTED: AtomicU64 = AtomicU64::new(0);
#[cfg(feature = "r01d-tlb-ack")]
static R01D_TEST_READ_MASK: AtomicU64 = AtomicU64::new(0);
#[cfg(feature = "r01d-tlb-ack")]
static R01D_TEST_BAD_READ_MASK: AtomicU64 = AtomicU64::new(0);
#[cfg(feature = "r01d-tlb-ack")]
static R01D_TEST_DUPLICATE_MASK: AtomicU64 = AtomicU64::new(0);
#[cfg(feature = "r01d-tlb-ack")]
static R01D_TEST_STALE_IPIS: AtomicU64 = AtomicU64::new(0);
#[cfg(feature = "r01d-tlb-ack")]
static R01D_CONCURRENT_ARMED: AtomicBool = AtomicBool::new(false);
#[cfg(feature = "r01d-tlb-ack")]
static R01D_CONCURRENT_AP3_READY: AtomicBool = AtomicBool::new(false);
#[cfg(feature = "r01d-tlb-ack")]
static R01D_CONCURRENT_BSP_EDIT_LOCKED: AtomicBool = AtomicBool::new(false);
#[cfg(feature = "r01d-tlb-ack")]
static R01D_CONCURRENT_AP3_ATTEMPTED: AtomicBool = AtomicBool::new(false);
#[cfg(feature = "r01d-tlb-ack")]
static R01D_CONCURRENT_AP3_DONE: AtomicBool = AtomicBool::new(false);
#[cfg(feature = "r01d-tlb-ack")]
static R01D_CONCURRENT_AP3_FRAME: AtomicU64 = AtomicU64::new(0);
#[cfg(feature = "r01d-tlb-ack-timeout")]
static R01D_TEST_WITHHOLD_CPU: AtomicU64 = AtomicU64::new(u64::MAX);

/// Read the raw hardware APIC identity; it is never an array index.
pub fn current_apic_id() -> u32 {
    // SAFETY: `lapic` is the direct-mapped LAPIC window at the constant `LAPIC_BASE`; `0x20 / 4` is the constant APIC ID register offset inside its 4KiB page.
    unsafe {
        let lapic = (LAPIC_BASE + crate::mm::address::DIRECT_MAP_OFFSET) as *const u32;
        let id_reg = lapic.add(0x20 / 4).read_volatile();
        id_reg >> 24
    }
}

#[cfg(feature = "r02b-i1-logical-topology")]
pub fn current_logical_cpu_id() -> Result<
    crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId,
    crate::arch::x86_64::smp_bootstrap_model::ModelError,
> {
    use crate::arch::x86_64::smp_bootstrap_model::{LogicalCpuId, ModelError};
    let apic_id = current_apic_id();
    match crate::arch::x86_64::smp::r02bi1_topology() {
        Ok(topology) => topology.apic_to_logical(apic_id),
        Err(_) if apic_id == crate::acpi::madt::current_bsp_apic_id() => Ok(LogicalCpuId::BSP),
        Err(_) => Err(ModelError::UnknownApicId),
    }
}

/// Current fixed-array index, derived from the canonical logical identity
/// whenever R0.2B-I.1 logical topology is active.
#[cfg(feature = "r02b-i1-logical-topology")]
pub fn current_cpu_index() -> usize {
    current_logical_cpu_id()
        .expect("current CPU must have logical identity")
        .index()
}

/// F-TLB-8 (non-topology only): sparse APIC id -> dense TLB index claim
/// table. `u8::MAX` marks an unclaimed id; registration allocates slots in
/// boot order so every array index stays < MAX_ONLINE_TLB_CPUS no matter how
/// sparse the platform's APIC ids are.
#[cfg(not(feature = "r02b-i1-logical-topology"))]
static APIC_TO_TLB_INDEX: [AtomicU8; 256] = {
    const UNCLAIMED: AtomicU8 = AtomicU8::new(u8::MAX);
    [UNCLAIMED; 256]
};
/// F-TLB-8 (non-topology only): reverse map for the send loop -- the IPI
/// needs the real APIC id back out of the dense target index.
#[cfg(not(feature = "r02b-i1-logical-topology"))]
static TLB_INDEX_TO_APIC: [AtomicU8; MAX_ONLINE_TLB_CPUS] = {
    const ZERO: AtomicU8 = AtomicU8::new(0);
    [ZERO; MAX_ONLINE_TLB_CPUS]
};
#[cfg(not(feature = "r02b-i1-logical-topology"))]
static NEXT_TLB_CPU_INDEX: AtomicU64 = AtomicU64::new(0);

/// F-TLB-8 (non-topology only): dense index for a raw APIC id, or None when
/// the CPU has not registered yet (callers fail closed on `usize::MAX`).
#[cfg(not(feature = "r02b-i1-logical-topology"))]
fn apic_to_tlb_index(apic_id: u32) -> Option<usize> {
    let mapped = APIC_TO_TLB_INDEX[apic_id as usize & 0xFF].load(Ordering::Acquire);
    (mapped != u8::MAX).then_some(mapped as usize)
}

#[cfg(not(feature = "r02b-i1-logical-topology"))]
pub fn current_cpu_index() -> usize {
    // F-TLB-8: the dense registration slot, never the raw APIC id -- an
    // unregistered CPU fails closed instead of indexing past the bound.
    apic_to_tlb_index(current_apic_id()).unwrap_or(usize::MAX)
}

/// Register an initialized scheduler CPU by its fixed array index.
fn register_online_cpu_index(cpu: usize, pml4: PhysAddr) -> Result<(), TlbShootdownError> {
    let bit = cpu_bit(cpu).ok_or(TlbShootdownError::UnsupportedCpu)?;
    ACTIVE_VSPACES[cpu].store(pml4.as_u64(), Ordering::Release);
    PENDING_VSPACES[cpu].store(0, Ordering::Release);
    // F-FTLB-REV-1: a quarantined CPU never rejoins target masks --
    // consult the quarantine record and refuse the resurrection.
    if QUARANTINED_TLB_CPUS.load(Ordering::Acquire) & bit != 0 {
        return Ok(());
    }
    ONLINE_TLB_CPUS.fetch_or(bit, Ordering::Release);
    // F-FTLB-REV-1 (corr-w25-fix-tlb-rev): mark_tlb_cpu_offline's
    // eviction is terminal for the boot, not advisory. The re-add leg
    // is real: publish_tlb is a certified idempotent,
    // duplicate-execution-safe commit-chain effect (smp.rs
    // help_commit_chain), so a retry/duplicate run re-enters here for
    // an evicted CPU. The refusal returns Ok because the commit-chain
    // closure is an infallible Fn() effect that .expect()s success --
    // this CPU's online state is already resolved as evicted. The
    // vspace records above still publish: they are the fail-closed
    // evidence the destroy consult reads, and a still-executing
    // quarantined CPU keeps them accurate.
    // Re-check after the OR: a quarantine that landed in the check..OR
    // gap still wins -- undo our own bit rather than resurrect.
    if QUARANTINED_TLB_CPUS.load(Ordering::Acquire) & bit != 0 {
        ONLINE_TLB_CPUS.fetch_and(!bit, Ordering::AcqRel);
        return Ok(());
    }
    crate::syscall::note_cpu_online(cpu);
    Ok(())
}

/// Register an initialized CPU by its canonical logical identity.
#[cfg(feature = "r02b-i1-logical-topology")]
pub fn register_online_cpu(
    logical: crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId,
    pml4: PhysAddr,
) -> Result<(), TlbShootdownError> {
    register_online_cpu_index(logical.index(), pml4)
}

/// Legacy registration API retained only while the logical-topology feature
/// is disabled. The argument is the raw APIC id; first sight of it allocates
/// the next dense index (F-TLB-8), so BSP -> slot 0 and APs -> slots 1.. in
/// boot order regardless of how sparse their hardware ids are.
#[cfg(not(feature = "r02b-i1-logical-topology"))]
pub fn register_online_cpu(apic_id: usize, pml4: PhysAddr) -> Result<(), TlbShootdownError> {
    let slot = match apic_to_tlb_index(apic_id as u32) {
        Some(slot) => slot,
        None => {
            let next = NEXT_TLB_CPU_INDEX.fetch_add(1, Ordering::AcqRel);
            if next >= MAX_ONLINE_TLB_CPUS as u64 {
                return Err(TlbShootdownError::UnsupportedCpu);
            }
            let slot = next as usize;
            APIC_TO_TLB_INDEX[apic_id & 0xFF].store(slot as u8, Ordering::Release);
            TLB_INDEX_TO_APIC[slot].store(apic_id as u8, Ordering::Release);
            slot
        }
    };
    register_online_cpu_index(slot, pml4)
}

/// Announce the CR3 a CPU is about to install.  The caller must follow this
/// with `publish_active_vspace` after the architectural CR3 write.
/// F-TLB-7: publishes are the deferred stale-mark drain site -- they run on
/// every dispatch's CR3 install and every syscall-entry re-sync, always
/// outside `PAGE_TABLE_EDIT_LOCK`, so an armed sweep is marked within one
/// publish of its shootdown completing.
pub fn publish_pending_vspace(cpu: usize, pml4: PhysAddr) {
    drain_stale_sweeps();
    // F-TLB-4: bounded by the online width -- dead slots 4..7 of the wider
    // tracked array are never written again.
    if cpu < MAX_ONLINE_TLB_CPUS {
        PENDING_VSPACES[cpu].store(pml4.as_u64(), Ordering::Release);
    }
}

/// Update the active-CR3 record after a completed CR3 switch.
pub fn publish_active_vspace(cpu: usize, pml4: PhysAddr) {
    drain_stale_sweeps();
    if cpu < MAX_ONLINE_TLB_CPUS {
        ACTIVE_VSPACES[cpu].store(pml4.as_u64(), Ordering::Release);
        PENDING_VSPACES[cpu].store(0, Ordering::Release);
    }
}

/// Synchronize a CPU's record at a safe syscall entry, clearing any pending
/// fast-path hand-off that already completed in assembly.
pub fn synchronize_current_vspace(cpu: usize) {
    if cpu >= MAX_ONLINE_TLB_CPUS {
        return;
    }
    let cr3: u64;
    // SAFETY: `mov {}, cr3` -- privileged op; operands/options declare the effects.
    unsafe {
        core::arch::asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack));
    }
    publish_active_vspace(cpu, PhysAddr::new(cr3 & 0x000F_FFFF_FFFF_F000));
}

/// F-MM-1-1: is any tracked CPU's published ACTIVE or PENDING record
/// `root`? ACTIVE is stamped from the real CR3 on every syscall entry
/// (`synchronize_current_vspace`) and after every scheduler install;
/// PENDING is stamped before every install. Every CR3-install path
/// publishes — fastpath, reply, and scheduler arms alike — so the union
/// is the authoritative live set: unlike a mutex-guarded affinity mask
/// it is maintained unconditionally and cannot be dropped under
/// contention. A stale PENDING bit conservatively answers `true` until
/// the next entry re-syncs — fail-closed for destroy.
pub fn vspace_recorded_live(root: PhysAddr) -> bool {
    let root_u64 = root.as_u64();
    // F-TLB-4: bounded by the online width -- slots past MAX_ONLINE_TLB_CPUS
    // are unreachable and could pin a dead PENDING record forever.
    for cpu in 0..MAX_ONLINE_TLB_CPUS {
        if ACTIVE_VSPACES[cpu].load(Ordering::Acquire) == root_u64
            || PENDING_VSPACES[cpu].load(Ordering::Acquire) == root_u64
        {
            return true;
        }
    }
    false
}

/// F-TLB-5: record a CPU loss. The ONLINE bit is cleared so later target
/// masks exclude the CPU, and the eviction is kept in `QUARANTINED_TLB_CPUS`
/// for diagnostics. The CPU's ACTIVE/PENDING records deliberately stay: a
/// wedged CPU can still be executing the root, so the records remain the
/// fail-closed evidence the destroy consult reads. Wired today by the
/// ack-deadline path -- a CPU that cannot acknowledge a shootdown cannot
/// safely remain a shootdown target; a future hot-unplug path performs the
/// same transition here.
pub fn mark_tlb_cpu_offline(cpu: usize) -> bool {
    let Some(bit) = cpu_bit(cpu) else {
        return false;
    };
    QUARANTINED_TLB_CPUS.fetch_or(bit, Ordering::AcqRel);
    ONLINE_TLB_CPUS.fetch_and(!bit, Ordering::AcqRel);
    true
}

/// F-IRQ-3: re-onboard a transiently-evicted live CPU. `mark_tlb_cpu_offline`
/// is fail-closed for a wedged CPU, but a CPU that was merely slow to
/// ack keeps running its recorded vspaces — without a re-onboard path
/// it is excluded from every future shootdown while holding stale TLB
/// state. This door is the sound re-admission and it is deliberately
/// the CPU's own: only the evicted CPU can flush its TLB.
///
/// Invariant (why ONLINE is set BEFORE the flush): an unmap committed
/// before the ONLINE set is covered by the full local flush below; an
/// unmap committed after the set names this CPU in its target mask and
/// is covered by the normal IPI -> CR3-reload path. A CPU that still
/// cannot ack is re-quarantined by the same ack deadline that evicted
/// it, so the fail-closed bound is unchanged. The boot-time re-add leg
/// stays refused (F-FTLB-REV-1: it cannot flush — this door can and
/// does).
pub fn unquarantine_tlb_cpu(cpu: usize) -> bool {
    let Some(bit) = cpu_bit(cpu) else {
        return false;
    };
    if QUARANTINED_TLB_CPUS.load(Ordering::Acquire) & bit == 0 {
        return false;
    }
    ONLINE_TLB_CPUS.fetch_or(bit, Ordering::AcqRel);
    // Full local TLB flush — a same-value CR3 reload drops every
    // non-global stale translation the eviction window left behind.
    // SAFETY: `mov cr3` -- privileged op; a same-value reload is the
    // defined full flush the shootdown handler itself uses.
    unsafe {
        let cr3: u64;
        core::arch::asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack));
        core::arch::asm!("mov cr3, {}", in(reg) cr3, options(nostack));
    }
    // corr-w25-mm (F-MM-4): the eviction record is terminal for the
    // boot -- the clear is gated on the CPU still being ONLINE after
    // the flush. A `mark_tlb_cpu_offline` whose ONLINE clear is
    // observed here completed inside the ONLINE-set..flush window; its
    // quarantine record, if our clear already ran, is re-set so the
    // terminal eviction stands instead of being silently erased.
    if ONLINE_TLB_CPUS.load(Ordering::Acquire) & bit == 0 {
        return false;
    }
    QUARANTINED_TLB_CPUS.fetch_and(!bit, Ordering::AcqRel);
    if ONLINE_TLB_CPUS.load(Ordering::Acquire) & bit == 0 {
        QUARANTINED_TLB_CPUS.fetch_or(bit, Ordering::AcqRel);
        return false;
    }
    true
}

/// F-IRQ-3: the liveness pulse — called from each CPU's own LAPIC
/// tick. A live-but-evicted CPU re-onboards here (its own flush is the
/// only sound one); a truly wedged CPU never ticks, so its quarantine
/// still binds.
pub fn maybe_reonboard_tlb_cpu() {
    let _ = unquarantine_tlb_cpu(current_cpu_index());
}

/// F-TLB-7: is a deferred stale-mark for `root` still armed? The scheduler
/// consults this next to `tlb_stale` on every dispatch so a thread whose
/// sweep has not drained yet is force-flushed anyway -- the arm..drain
/// window is closed by construction.
pub fn stale_sweep_pending_for(root: PhysAddr) -> bool {
    // F-VS-8: the consult gates on the armed bit, not the count --
    // an arm commits at its slot store, so any consult that lands
    // after the store must observe the mark regardless of what the
    // count read.
    let root_u64 = root.as_u64();
    if PENDING_STALE_SWEEPS.iter().any(|slot| {
        let armed = slot.load(Ordering::Acquire);
        armed & 1 != 0 && armed & !0xFFF == root_u64
    }) {
        return true;
    }
    let overflow = PENDING_STALE_OVERFLOW.load(Ordering::Acquire);
    overflow & 1 != 0 && overflow & !0xFFF == root_u64
}

/// F-TLB-7: record a completed vspace shootdown's stale-mark target. The
/// sweep itself is deferred to `drain_stale_sweeps` so it never runs under
/// the caller's `PAGE_TABLE_EDIT_LOCK`. Bit 0 marks the slot armed; roots
/// are 4KiB-aligned so the low bits are free.
fn arm_stale_sweep(pml4: PhysAddr) {
    // F-VS-8 (fix-w25-vspace-memory): the count lands BEFORE the slot
    // store -- the arm is only complete once the armed slot is visible,
    // so a concurrent consult can never read a committed-but-invisible
    // mark. A wrapped cursor probes for a clear slot instead of
    // overwriting a still-armed one. A duplicate arm for a root that is
    // already pending (ring or overflow) coalesces. When every ring slot
    // holds a distinct armed root, the ninth root is recorded in
    // `PENDING_STALE_OVERFLOW` for `drain_stale_sweeps` -- never swept here.
    if stale_sweep_pending_for(pml4) {
        return;
    }
    PENDING_STALE_COUNT.fetch_add(1, Ordering::AcqRel);
    let start = (PENDING_STALE_CURSOR.fetch_add(1, Ordering::AcqRel) as usize) % STALE_SWEEP_SLOTS;
    let mut slot = start;
    for _ in 0..STALE_SWEEP_SLOTS {
        if PENDING_STALE_SWEEPS[slot].load(Ordering::Acquire) & 1 == 0 {
            PENDING_STALE_SWEEPS[slot].store(pml4.as_u64() | 1, Ordering::Release);
            return;
        }
        slot = (slot + 1) % STALE_SWEEP_SLOTS;
    }
    if PENDING_STALE_OVERFLOW
        .compare_exchange(
            0,
            pml4.as_u64() | 1,
            Ordering::AcqRel,
            Ordering::Acquire,
        )
        .is_ok()
    {
        return;
    }
    let overflow_armed = PENDING_STALE_OVERFLOW.load(Ordering::Acquire);
    if overflow_armed & 1 != 0 && overflow_armed & !0xFFF == pml4.as_u64() {
        PENDING_STALE_COUNT.fetch_sub(1, Ordering::AcqRel);
        return;
    }
    // Distinct root already occupies overflow -- record saturation so drain
    // can conservative-sweep every inactive thread instead of dropping it.
    PENDING_STALE_SATURATED.store(1, Ordering::Release);
}

/// F-TLB-7: run any armed stale-mark sweeps. Called from the vspace publish
/// paths (every CR3 install and every syscall-entry re-sync), i.e. always
/// outside `PAGE_TABLE_EDIT_LOCK` and `TLB_COORDINATOR`. Per slot the order
/// is sweep-then-claim: concurrent drainers may sweep the same root twice
/// (marks are idempotent), but only the compare-exchange winner releases the
/// armed slot, and a dispatch that observes the cleared slot with Acquire
/// also observes the marks the winner wrote before its Release store.
fn drain_stale_sweeps() {
    if PENDING_STALE_COUNT.load(Ordering::Acquire) == 0
        && PENDING_STALE_SATURATED.load(Ordering::Acquire) == 0
    {
        return;
    }
    for slot in &PENDING_STALE_SWEEPS {
        let armed = slot.load(Ordering::Acquire);
        if armed & 1 == 0 {
            continue;
        }
        mark_inactive_threads_stale(PhysAddr::new(armed & !0xFFF));
        if slot
            .compare_exchange(armed, 0, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
        {
            PENDING_STALE_COUNT.fetch_sub(1, Ordering::AcqRel);
        }
    }
    let overflow = PENDING_STALE_OVERFLOW.load(Ordering::Acquire);
    if overflow & 1 != 0 {
        mark_inactive_threads_stale(PhysAddr::new(overflow & !0xFFF));
        if PENDING_STALE_OVERFLOW
            .compare_exchange(overflow, 0, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
        {
            PENDING_STALE_COUNT.fetch_sub(1, Ordering::AcqRel);
        }
    }
    if PENDING_STALE_SATURATED.swap(0, Ordering::AcqRel) != 0 {
        mark_all_threads_stale();
        PENDING_STALE_OVERFLOW.store(0, Ordering::Release);
        let armed = pending_stale_armed_slots();
        PENDING_STALE_COUNT.store(armed, Ordering::Release);
    }
}

/// Saturation recovery: a distinct root was lost because ring and overflow
/// were both full, so no pending-root consult can cover it any more. Mark
/// EVERY TCB, including Running ones: an extra CR3 reload at the next
/// dispatch is acceptable, a stale translation is not. A Running thread is
/// consumed by the dispatch arm (`scheduler.rs` real switch) or the repick
/// arm (same-thread re-pick, which must flush itself), never by this sweep.
fn mark_all_threads_stale() {
    for idx in 0..crate::sched::scheduler::MAX_THREADS {
        let mut thread = crate::sched::scheduler::THREADS[idx].lock();
        if let Some(ref mut entry) = *thread {
            entry.tcb.tlb_stale.store(true, Ordering::Release);
        }
    }
}

fn pending_stale_armed_slots() -> u64 {
    let ring = PENDING_STALE_SWEEPS
        .iter()
        .filter(|slot| slot.load(Ordering::Acquire) & 1 != 0)
        .count() as u64;
    let overflow = PENDING_STALE_OVERFLOW.load(Ordering::Acquire);
    ring + if overflow & 1 != 0 { 1 } else { 0 }
}

/// Send a TLB shootdown IPI to an already-resolved xAPIC destination.
/// A dropped send propagates typed like the logical-topology arm
/// (F-MM-3): the caller faults the request instead of proceeding to
/// `WaitingForAcks`, so a healthy remote that was never IPI'd is not
/// quarantined as if dead.
#[cfg(not(feature = "r02b-i1-logical-topology"))]
// SAFETY: contract -- `apic_id`/`logical` names a live AP; LAPIC window mapped.
unsafe fn send_tlb_shootdown_ipi_apic(apic_id: u8) -> Result<(), TlbShootdownError> {
    // F-IRQ-2: the spin + ICR_HI -> ICR_LO pair runs IRQ-atomic like
    // every other post-boot send — a preempted send could otherwise
    // commit this send's HI with an ISR's LO (torn pair).
    crate::arch::x86_64::interrupts::without_interrupts(|| {
        let lapic = (LAPIC_BASE + crate::mm::address::DIRECT_MAP_OFFSET) as *mut u32;
        // SAFETY: `lapic` is the direct-mapped LAPIC window at the constant `LAPIC_BASE`; the `0x300 / 4`/`0x310 / 4` ICR register offsets are constants inside its 4KiB page.
        unsafe {
            // corr-w25-fix-irq-ipi-rev (F-IIRQ-REV-2): the delivery-pending
            // wait is bounded -- the shared `icr_wait_idle` budget, so a
            // wedged delivery bit drops the send (counted on
            // ICR_DELIVERY_TIMEOUTS) instead of parking this CPU at IF=0
            // forever inside the without_interrupts hold.
            // corr-w25-mm (F-MM-3): the drop now propagates typed -- the
            // same send-failure variant the topology arm reports -- so the
            // caller faults the shootdown rather than evicting a target
            // that was never IPI'd.
            if !crate::arch::x86_64::smp::icr_wait_idle() {
                return Err(TlbShootdownError::UnsupportedCpu);
            }
            lapic.add(0x310 / 4).write_volatile((apic_id as u32) << 24);
            // F-IRQ-8: Fixed delivery needs the Level-Assert bit —
            // every smp.rs sender writes `0x0000_4000 | vector`; the
            // bare vector left bit 14 clear (Level-Deassert), which
            // real APICs never deliver.
            lapic.add(0x300 / 4).write_volatile(0x0000_4000 | TLB_IPI_VECTOR);
        }
        Ok(())
    })
}

/// Send a shootdown to a logical CPU.  APIC identity is resolved only at the
/// architectural IPI boundary in `smp::send_ipi_to_logical`.
#[cfg(feature = "r02b-i1-logical-topology")]
// SAFETY: contract -- `apic_id`/`logical` names a live AP; LAPIC window mapped.
pub unsafe fn send_tlb_shootdown_ipi(
    logical: crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId,
) -> Result<(), TlbShootdownError> {
    // SAFETY: callee contract -- IPI via the mapped LAPIC window.
    unsafe { crate::arch::x86_64::smp::send_ipi_to_logical(logical, TLB_IPI_VECTOR as u8) }
        .map_err(|_| TlbShootdownError::UnsupportedCpu)
}

/// Legacy raw-APIC shootdown API, unavailable when logical topology is active.
/// Same send-failure contract as the logical-topology arm (F-MM-3).
#[cfg(not(feature = "r02b-i1-logical-topology"))]
// SAFETY: contract -- `apic_id`/`logical` names a live AP; LAPIC window mapped.
pub unsafe fn send_tlb_shootdown_ipi(apic_id: u8) -> Result<(), TlbShootdownError> {
    // SAFETY: callee contract -- IPI via the mapped LAPIC window.
    unsafe { send_tlb_shootdown_ipi_apic(apic_id) }
}

/// F-20-9/F-20-4 test seam (bringup-self-tests only): forces every
/// shootdown to report `TimedOut` — models a wedged CPU without needing
/// a real non-ACKing AP. Drives the map_page rollback path and the
/// shootdown-pending re-drive deterministically.
#[cfg(feature = "bringup-self-tests")]
static TLB_TEST_FORCE_TIMEOUT: AtomicBool = AtomicBool::new(false);

#[cfg(feature = "bringup-self-tests")]
pub fn test_set_force_timeout(v: bool) {
    TLB_TEST_FORCE_TIMEOUT.store(v, Ordering::SeqCst);
}

/// The acknowledged replacement for the previous fire-and-forget shootdown.
/// A successful return authorizes callers to reclaim a removed leaf frame.
pub fn flush_vspace_invalidations_batched(
    pml4: PhysAddr,
    pages: &[VirtAddr],
    operation: ShootdownOperation,
) -> Result<(), TlbShootdownError> {
    if pages.is_empty() {
        return Ok(());
    }
    #[cfg(feature = "bringup-self-tests")]
    if TLB_TEST_FORCE_TIMEOUT.load(Ordering::SeqCst) {
        return Err(TlbShootdownError::TimedOut {
            id: 0,
            target_mask: 0,
            acknowledged_mask: 0,
        });
    }
    let initiator = current_cpu_index();
    let local_bit = cpu_bit(initiator).ok_or(TlbShootdownError::UnsupportedCpu)?;
    let _serial = TLB_COORDINATOR.lock();

    let online_mask =
        ONLINE_TLB_CPUS.load(Ordering::Acquire) & ONLINE_TLB_CPU_MASK & TRACKED_CPU_MASK;
    // A CPU is a target while it executes this CR3 or has announced that it
    // will install it.  The initiator is included for its local invalidation
    // even when it edits a not-yet-active child VSpace.
    let mut active_match_mask = 0u64;
    let mut pending_match_mask = 0u64;
    for cpu in 0..MAX_ONLINE_TLB_CPUS {
        let bit = 1u64 << cpu;
        if online_mask & bit != 0 {
            if ACTIVE_VSPACES[cpu].load(Ordering::Acquire) == pml4.as_u64() {
                active_match_mask |= bit;
            }
            if PENDING_VSPACES[cpu].load(Ordering::Acquire) == pml4.as_u64() {
                pending_match_mask |= bit;
            }
        }
    }
    let mut target_mask = crate::mm::tlb_targets::cr3_shootdown_targets(
        online_mask,
        active_match_mask,
        pending_match_mask,
        initiator,
    );
    target_mask |= local_bit;

    match drive_shootdown(pml4, pages, operation, initiator, target_mask) {
        Ok((id, acknowledged)) => {
            // F-TLB-7: arm the deferred stale-mark sweep instead of running
            // it here -- the caller's PAGE_TABLE_EDIT_LOCK spans this call
            // and the 256-entry THREADS sweep must not run under it.
            arm_stale_sweep(pml4);
            // F-TLB-1: the terminal store rides the coordinator hold -- a
            // post-release store is unordered against the next initiator's
            // publish and could clobber its live Published/IpisSent/
            // WaitingForAcks state into a guaranteed spurious TimedOut.
            REQUEST_STATE.store(ShootdownState::Completed as u8, Ordering::Release);
            drop(_serial);
            r01d_trace("TLB_COMPLETE", id, pml4, initiator, acknowledged);
            Ok(())
        }
        Err(err) => Err(err),
    }
}

/// F-MM-1-2: acknowledged invalidation for an edit to the shared kernel
/// half. Direct-map installs are reachable under every CR3 because the
/// upper-half tables are shared by every VSpace, so the stale set is
/// every online tracked CPU — not a CR3-matched subset. The initiator
/// invalidates locally inside the batch; the IPI handler's full CR3
/// reload covers every remote CPU. Direct-map entries are non-global,
/// so a scheduled-out thread's later CR3 switch flushes them — no
/// stale-mark sweep is needed for the shared half. `vspace_label`
/// rides the request/trace fields for observability only.
pub fn flush_kernel_mappings_batched(
    vspace_label: PhysAddr,
    pages: &[VirtAddr],
    operation: ShootdownOperation,
) -> Result<(), TlbShootdownError> {
    if pages.is_empty() {
        return Ok(());
    }
    #[cfg(feature = "bringup-self-tests")]
    if TLB_TEST_FORCE_TIMEOUT.load(Ordering::SeqCst) {
        return Err(TlbShootdownError::TimedOut {
            id: 0,
            target_mask: 0,
            acknowledged_mask: 0,
        });
    }
    let initiator = current_cpu_index();
    let local_bit = cpu_bit(initiator).ok_or(TlbShootdownError::UnsupportedCpu)?;
    let _serial = TLB_COORDINATOR.lock();

    let online_mask =
        ONLINE_TLB_CPUS.load(Ordering::Acquire) & ONLINE_TLB_CPU_MASK & TRACKED_CPU_MASK;
    let mut target_mask =
        crate::mm::tlb_targets::shared_kernel_shootdown_targets(online_mask, initiator);
    target_mask |= local_bit;

    match drive_shootdown(vspace_label, pages, operation, initiator, target_mask) {
        Ok((id, acknowledged)) => {
            // F-TLB-1: same epoch rule -- a terminal store never races a
            // successor's publish. No stale sweep (shared-half entries are
            // non-global and leave TLBs at the shootdown itself).
            REQUEST_STATE.store(ShootdownState::Completed as u8, Ordering::Release);
            drop(_serial);
            r01d_trace("TLB_COMPLETE", id, vspace_label, initiator, acknowledged);
            Ok(())
        }
        Err(err) => Err(err),
    }
}

/// Publish one shootdown request, IPI every targeted remote CPU, and
/// spin for the acknowledged mask. Caller holds `TLB_COORDINATOR` and
/// consumes the `(request id, acknowledged mask)` on success — the
/// coordinator release, Completed store, and per-caller follow-up stay
/// at the call site so the ordering discipline lives with the lock.
fn drive_shootdown(
    vspace: PhysAddr,
    pages: &[VirtAddr],
    operation: ShootdownOperation,
    initiator: usize,
    target_mask: u64,
) -> Result<(u64, u64), TlbShootdownError> {
    let id = next_nonzero_id();
    // F-TLB-2: odd sequence -- the request fields are being republished, so
    // a handler that sampled the previous epoch's (state, id, mask) knows it
    // is looking at a torn pair and must not ack it.
    PUBLISH_SEQ.fetch_add(1, Ordering::AcqRel);
    REQUEST_ID.store(id, Ordering::Relaxed);
    REQUEST_VSPACE.store(vspace.as_u64(), Ordering::Relaxed);
    REQUEST_GENERATION.store(id, Ordering::Relaxed);
    REQUEST_VIRTUAL_ADDRESS.store(pages[0].as_u64(), Ordering::Relaxed);
    REQUEST_PAGE_COUNT.store(pages.len() as u64, Ordering::Relaxed);
    REQUEST_INITIATOR.store(initiator as u64, Ordering::Relaxed);
    REQUEST_TARGET_MASK.store(target_mask, Ordering::Relaxed);
    REQUEST_OPERATION.store(operation as u8, Ordering::Relaxed);
    ACKNOWLEDGED_MASK.store(0, Ordering::Relaxed);
    REQUEST_STATE.store(ShootdownState::Preparing as u8, Ordering::Relaxed);
    #[cfg(feature = "r01e-tcb-pf-diagnostic")]
    for stage in &R01E_TLB_HANDLER_STAGE {
        stage.store(0, Ordering::Relaxed);
    }

    local_invalidate(pages);
    // All request fields above happen-before a handler that observes Published.
    REQUEST_STATE.store(ShootdownState::Published as u8, Ordering::Release);
    // F-TLB-2: seal the epoch -- (id, mask, state) is now stable under an
    // even PUBLISH_SEQ. A handler that saw the sequence odd or sees it move
    // past the even value bails instead of completing a torn ack.
    PUBLISH_SEQ.fetch_add(1, Ordering::AcqRel);
    r01d_trace("TLB_PUBLISH", id, vspace, initiator, target_mask);

    for cpu in 0..MAX_ONLINE_TLB_CPUS {
        let bit = 1u64 << cpu;
        if cpu != initiator && target_mask & bit != 0 {
            r01d_trace("TLB_IPI_SEND", id, vspace, cpu, target_mask);
            #[cfg(feature = "r02b-i1-logical-topology")]
            {
                let logical =
                    crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId::try_new(cpu as u8)
                        .expect("TLB target mask must contain only logical CPU IDs");
                // SAFETY: callee contract -- IPI via the mapped LAPIC window.
                // F-TLB-3: a mid-loop send failure terminates the request
                // before the error propagates -- nothing stays
                // handler-acceptable (Published) on a dead request.
                if let Err(err) = unsafe { send_tlb_shootdown_ipi(logical) } {
                    REQUEST_STATE.store(ShootdownState::Faulted as u8, Ordering::Release);
                    r01d_trace("TLB_FAULT", id, vspace, cpu, target_mask);
                    return Err(err);
                }
            }
            #[cfg(not(feature = "r02b-i1-logical-topology"))]
            // SAFETY: callee contract -- IPI via the mapped LAPIC window.
            // F-TLB-8: `cpu` is the dense TLB index; the IPI needs the real
            // APIC id recorded at registration, not `cpu as u8` (which only
            // happened to be right when APIC ids were dense 0..3).
            // corr-w25-mm (F-MM-3): a dropped send faults the request
            // exactly like the topology arm -- nothing stays
            // handler-acceptable (Published) on a dead request, and no
            // un-IPI'd target burns the ack deadline.
            if let Err(err) =
                unsafe { send_tlb_shootdown_ipi(TLB_INDEX_TO_APIC[cpu].load(Ordering::Acquire)) }
            {
                REQUEST_STATE.store(ShootdownState::Faulted as u8, Ordering::Release);
                r01d_trace("TLB_FAULT", id, vspace, cpu, target_mask);
                return Err(err);
            }
        }
    }

    REQUEST_STATE.store(ShootdownState::IpisSent as u8, Ordering::Release);
    acknowledge_local(id, initiator, target_mask);
    r01d_trace(
        "TLB_LOCAL_INVALIDATE",
        id,
        vspace,
        initiator,
        ACKNOWLEDGED_MASK.load(Ordering::Acquire),
    );
    REQUEST_STATE.store(ShootdownState::WaitingForAcks as u8, Ordering::Release);

    // F-TLB-5: the ack wait is deadline-bounded (TSC cycles), not a bare
    // machine-speed spin count -- a wedged CPU is defined as a duration.
    // TLB_ACK_SPIN_LIMIT stays only as a pathological-timekeeping backstop.
    let deadline = crate::arch::x86_64::bootstrap_deadline::read_ordered_tsc()
        .wrapping_add(TLB_ACK_DEADLINE_TSC);
    let mut spins = 0usize;
    let mut acknowledged = ACKNOWLEDGED_MASK.load(Ordering::Acquire);
    loop {
        if acknowledged == target_mask && ACK_FOR_ID.load(Ordering::Acquire) == id {
            return Ok((id, acknowledged));
        }
        spins += 1;
        let now = crate::arch::x86_64::bootstrap_deadline::read_ordered_tsc();
        if now.wrapping_sub(deadline) < (1u64 << 63) || spins > TLB_ACK_SPIN_LIMIT * 64 {
            break;
        }
        core::hint::spin_loop();
        acknowledged = ACKNOWLEDGED_MASK.load(Ordering::Acquire);
    }

    REQUEST_STATE.store(ShootdownState::TimedOut as u8, Ordering::Release);
    r01d_trace("TLB_TIMEOUT", id, vspace, initiator, acknowledged);
    // F-TLB-5: every target that never acknowledged is recorded as a CPU
    // loss -- its ONLINE bit is cleared so the next shootdown stops
    // targeting it, which ends the old "wedged AP poisons every unmap
    // permanently" mode. Records stay (see mark_tlb_cpu_offline).
    let missing = target_mask & !acknowledged;
    for cpu in 0..MAX_ONLINE_TLB_CPUS {
        if missing & (1u64 << cpu) != 0 {
            mark_tlb_cpu_offline(cpu);
        }
    }
    #[cfg(feature = "r01e-tcb-pf-diagnostic")]
    crate::serial_println!(
        "[R01E] TLB_TIMEOUT_DIAG id={} target={:#x} ack={:#x} stages=[{},{},{},{}]",
        id,
        target_mask,
        acknowledged,
        R01E_TLB_HANDLER_STAGE[0].load(Ordering::Acquire),
        R01E_TLB_HANDLER_STAGE[1].load(Ordering::Acquire),
        R01E_TLB_HANDLER_STAGE[2].load(Ordering::Acquire),
        R01E_TLB_HANDLER_STAGE[3].load(Ordering::Acquire),
    );
    Err(TlbShootdownError::TimedOut {
        id,
        target_mask,
        acknowledged_mask: acknowledged,
    })
}

/// IPI context: acquire the published request, invalidate locally, then emit
/// at most one bit for the request ID.  No lock or serial logging is used here.
pub fn handle_tlb_shootdown_ipi() {
    let cpu = current_cpu_index();
    #[cfg(feature = "r01e-tcb-pf-diagnostic")]
    if cpu < MAX_ONLINE_TLB_CPUS {
        R01E_TLB_HANDLER_STAGE[cpu].store(1, Ordering::Relaxed);
    }
    // F-TLB-2: the (state, id, mask) triple is read under the publish
    // sequence. An odd sequence means a republish is in flight; a moved
    // sequence after the fields are sampled means this handler straddled it
    // -- either way the assembled pair is torn and must not ack, or a stale
    // bit lands inside a successor's strict-equality ACKNOWLEDGED_MASK.
    let seq = PUBLISH_SEQ.load(Ordering::Acquire);
    if seq & 1 != 0 {
        return;
    }
    let state = REQUEST_STATE.load(Ordering::Acquire);
    if state != ShootdownState::Published as u8
        && state != ShootdownState::IpisSent as u8
        && state != ShootdownState::WaitingForAcks as u8
    {
        #[cfg(feature = "r01d-tlb-ack")]
        R01D_TEST_STALE_IPIS.fetch_add(1, Ordering::Relaxed);
        return;
    }
    let id = REQUEST_ID.load(Ordering::Acquire);
    let Some(bit) = cpu_bit(cpu) else { return };
    let target_mask = REQUEST_TARGET_MASK.load(Ordering::Acquire);
    if PUBLISH_SEQ.load(Ordering::Acquire) != seq {
        return;
    }
    // F-FTLB-REV-2 (corr-w25-fix-tlb-rev): re-verify request IDENTITY
    // before invalidating, not phase equality. The request's own
    // Published->IpisSent / IpisSent->WaitingForAcks advances legitimately
    // move REQUEST_STATE under a stalled handler -- the old phase-equality
    // gate dropped a targeted ack and manufactured a spurious TimedOut
    // that quarantined a healthy CPU. A terminated-without-republish
    // request keeps its id, so this arm can only waste one redundant CR3
    // reload; a republish changes REQUEST_ID and is refused here, and
    // acknowledge_local re-verifies the same id before accepting a bit,
    // so a torn sample can never land an ack.
    if REQUEST_ID.load(Ordering::Acquire) != id {
        return;
    }
    if target_mask & bit == 0 {
        return;
    }
    #[cfg(feature = "r01e-tcb-pf-diagnostic")]
    if cpu < MAX_ONLINE_TLB_CPUS {
        R01E_TLB_HANDLER_STAGE[cpu].store(2, Ordering::Relaxed);
    }
    #[cfg(feature = "r01d-tlb-ack-timeout")]
    if R01D_TEST_WITHHOLD_CPU.load(Ordering::Acquire) == cpu as u64 {
        return;
    }

    // SAFETY: `mov {}, cr3` -- privileged op; operands/options declare the effects.
    unsafe {
        let cr3: u64;
        core::arch::asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack));
        core::arch::asm!("mov cr3, {}", in(reg) cr3, options(nostack));
    }
    #[cfg(feature = "r01e-tcb-pf-diagnostic")]
    if cpu < MAX_ONLINE_TLB_CPUS {
        R01E_TLB_HANDLER_STAGE[cpu].store(3, Ordering::Relaxed);
    }
    r01d_remote_fixture_read(cpu, bit);
    acknowledge_local(id, cpu, target_mask);
    #[cfg(feature = "r01e-tcb-pf-diagnostic")]
    if cpu < MAX_ONLINE_TLB_CPUS {
        R01E_TLB_HANDLER_STAGE[cpu].store(4, Ordering::Release);
    }
    #[cfg(feature = "r01d-tlb-ack")]
    if R01D_TEST_PHASE.load(Ordering::Acquire) == R01D_DUPLICATE {
        acknowledge_local(id, cpu, target_mask);
    }
}

fn local_invalidate(pages: &[VirtAddr]) {
    for &page in pages {
        // SAFETY: `invlpg [{}]` -- privileged op; operands/options declare the effects.
        unsafe {
            core::arch::asm!("invlpg [{}]", in(reg) page.as_u64(), options(nostack, preserves_flags));
        }
    }
}

/// Full local TLB flush: a same-value CR3 reload drops every non-global
/// translation on this CPU (the shootdown handler and the CPU-reonboard
/// path use the same idiom). Needed when a deferred stale-sweep mark must
/// be honoured without a vspace switch -- the same-root repick arm.
pub(crate) fn flush_local_tlb_all() {
    // SAFETY: `mov cr3` -- privileged op; a same-value reload is the
    // defined full flush and changes no paging state.
    unsafe {
        let cr3: u64;
        core::arch::asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack));
        core::arch::asm!("mov cr3, {}", in(reg) cr3, options(nostack));
    }
}

fn acknowledge_local(id: u64, cpu: usize, target_mask: u64) {
    let Some(bit) = cpu_bit(cpu) else { return };
    if REQUEST_ID.load(Ordering::Acquire) != id || target_mask & bit == 0 {
        return;
    }
    let previous = ACKNOWLEDGED_MASK.fetch_or(bit, Ordering::AcqRel);
    // Tag the mask with the request this ack belongs to, so a stale handler
    // cannot let a newer request complete without its own invalidations.
    ACK_FOR_ID.store(id, Ordering::Release);
    #[cfg(feature = "r01d-tlb-ack")]
    if previous & bit != 0 {
        R01D_TEST_DUPLICATE_MASK.fetch_or(bit, Ordering::Release);
    }
}

fn mark_inactive_threads_stale(pml4: PhysAddr) {
    for idx in 0..crate::sched::scheduler::MAX_THREADS {
        let mut thread = crate::sched::scheduler::THREADS[idx].lock();
        if let Some(ref mut entry) = *thread {
            if entry.tcb.vspace_root == pml4 && entry.tcb.state != ThreadState::Running {
                entry.tcb.tlb_stale.store(true, Ordering::Release);
            }
        }
    }
}

fn cpu_bit(cpu: usize) -> Option<u64> {
    (cpu < MAX_ONLINE_TLB_CPUS).then(|| 1u64 << cpu)
}

fn next_nonzero_id() -> u64 {
    loop {
        let id = NEXT_SHOOTDOWN_ID
            .fetch_add(1, Ordering::Relaxed)
            .wrapping_add(1);
        if id != 0 {
            return id;
        }
    }
}

/// Feature-only scheduler-loop worker.  It is a real AP3 execution context,
/// not an IPI handler: it attempts its own VMM unmap while BSP owns the PTE
/// edit lock, then completes only after the BSP operation releases it.
#[cfg(feature = "r01d-tlb-ack")]
pub fn r01d_ap_idle_poll(cpu: usize) {
    if cpu != 3 || !R01D_CONCURRENT_ARMED.load(Ordering::Acquire) {
        return;
    }
    R01D_CONCURRENT_AP3_READY.store(true, Ordering::Release);
    while !R01D_CONCURRENT_BSP_EDIT_LOCKED.load(Ordering::Acquire) {
        core::hint::spin_loop();
    }
    R01D_CONCURRENT_AP3_ATTEMPTED.store(true, Ordering::Release);
    let root = crate::mm::vmm::active_pml4();
    let mut vmm = crate::mm::vmm::PageTableManager::new_for_process(root);
    let frame = vmm
        .unmap_page(VirtAddr::new(R01D_CONCURRENT_AP3_VA))
        .expect("[R01D] AP3 concurrent fixture mapping missing");
    R01D_CONCURRENT_AP3_FRAME.store(frame.as_u64(), Ordering::Release);
    R01D_CONCURRENT_AP3_DONE.store(true, Ordering::Release);
}

#[cfg(not(feature = "r01d-tlb-ack"))]
#[inline]
pub fn r01d_ap_idle_poll(_cpu: usize) {}

/// Called immediately before a public VMM unmap waits for the edit lock.
#[cfg(feature = "r01d-tlb-ack")]
pub fn r01d_vmm_edit_attempt(virt: VirtAddr) {
    if R01D_CONCURRENT_ARMED.load(Ordering::Acquire)
        && current_cpu_index() == 3
        && virt.as_u64() == R01D_CONCURRENT_AP3_VA
    {
        R01D_CONCURRENT_AP3_ATTEMPTED.store(true, Ordering::Release);
    }
}

#[cfg(not(feature = "r01d-tlb-ack"))]
#[inline]
pub fn r01d_vmm_edit_attempt(_virt: VirtAddr) {}

/// Called after the PTE edit lock is held. BSP waits for AP3's competing
/// attempt before changing its own PTE, making serialization observable.
#[cfg(feature = "r01d-tlb-ack")]
pub fn r01d_vmm_edit_locked(virt: VirtAddr) {
    if R01D_CONCURRENT_ARMED.load(Ordering::Acquire)
        && current_cpu_index() == 0
        && virt.as_u64() == R01D_CONCURRENT_BSP_VA
    {
        R01D_CONCURRENT_BSP_EDIT_LOCKED.store(true, Ordering::Release);
        for _ in 0..TLB_ACK_SPIN_LIMIT {
            if R01D_CONCURRENT_AP3_ATTEMPTED.load(Ordering::Acquire) {
                return;
            }
            core::hint::spin_loop();
        }
        panic!("[R01D] AP3 never attempted the concurrent unmap");
    }
}

#[cfg(not(feature = "r01d-tlb-ack"))]
#[inline]
pub fn r01d_vmm_edit_locked(_virt: VirtAddr) {}

#[cfg(feature = "r01d-tlb-ack")]
fn r01d_remote_fixture_read(cpu: usize, bit: u64) {
    let phase = R01D_TEST_PHASE.load(Ordering::Acquire);
    if phase == 0 {
        return;
    }
    // SAFETY: `u64)` names the window/frame mapped or bounded above.
    let observed = unsafe { (R01D_TEST_VA as *const u64).read_volatile() };
    if observed != R01D_TEST_EXPECTED.load(Ordering::Acquire) {
        R01D_TEST_BAD_READ_MASK.fetch_or(bit, Ordering::Release);
    }
    R01D_TEST_READ_MASK.fetch_or(bit, Ordering::Release);
    let _ = cpu;
}

#[cfg(not(feature = "r01d-tlb-ack"))]
#[inline]
fn r01d_remote_fixture_read(_cpu: usize, _bit: u64) {}

/// Disposable runtime fixture.  It uses two test-owned frames and a previously
/// unmapped kernel VA.  Each remote CPU first fills a TLB entry for frame A;
/// after the PTE changes to frame B, the IPI handler reloads CR3 and must read
/// B.  Frames are freed only after the acknowledged final unmap.
#[cfg(feature = "r01d-tlb-ack")]
pub fn run_r01d_runtime_smoke() {
    use crate::mm::address::DIRECT_MAP_OFFSET;
    use crate::mm::vmm::{PageFlags, VMM};

    let remote_mask = ONLINE_TLB_CPUS.load(Ordering::Acquire) & ONLINE_TLB_CPU_MASK & !1;
    assert!(
        remote_mask & (1 << 3) != 0,
        "[R01D] AP3 is required for the two-CPU fixture"
    );
    let frame_a = crate::mm::pmm::PMM
        .lock()
        .allocate(0)
        .expect("[R01D] frame A allocation");
    let frame_b = crate::mm::pmm::PMM
        .lock()
        .allocate(0)
        .expect("[R01D] frame B allocation");
    // SAFETY: `frame_a`/`frame_b` are PMM-owned frames allocated just above; the writes hit their direct-map pages.
    unsafe {
        ((frame_a.as_u64() + DIRECT_MAP_OFFSET) as *mut u64).write_volatile(0xA11C_E001_A11C_E001);
        ((frame_b.as_u64() + DIRECT_MAP_OFFSET) as *mut u64).write_volatile(0xB22D_E002_B22D_E002);
    }

    let test_va = VirtAddr::new(R01D_TEST_VA);
    let flags = PageFlags::KERNEL_DATA;
    let root = crate::mm::vmm::active_pml4();
    let mut vmm = VMM.lock();
    assert!(
        vmm.translate(test_va).is_none(),
        "[R01D] fixture VA already mapped"
    );

    R01D_TEST_BAD_READ_MASK.store(0, Ordering::Release);
    R01D_TEST_READ_MASK.store(0, Ordering::Release);
    R01D_TEST_EXPECTED.store(0xA11C_E001_A11C_E001, Ordering::Release);
    R01D_TEST_PHASE.store(R01D_FILL, Ordering::Release);
    vmm.map_page(test_va, frame_a, flags).expect("[R01D] map_page frame_a");
    assert_eq!(
        R01D_TEST_BAD_READ_MASK.load(Ordering::Acquire),
        0,
        "[R01D] remote CPU observed wrong frame A pattern"
    );
    assert_eq!(
        R01D_TEST_READ_MASK.load(Ordering::Acquire) & remote_mask,
        remote_mask,
        "[R01D] not every online remote CPU filled the fixture TLB"
    );
    crate::serial_println!("[R01D] local shootdown passed");
    crate::serial_println!("[R01D] two-cpu acknowledged shootdown passed");

    R01D_TEST_BAD_READ_MASK.store(0, Ordering::Release);
    R01D_TEST_READ_MASK.store(0, Ordering::Release);
    R01D_TEST_EXPECTED.store(0xB22D_E002_B22D_E002, Ordering::Release);
    R01D_TEST_PHASE.store(R01D_VERIFY, Ordering::Release);
    vmm.map_page(test_va, frame_b, flags).expect("[R01D] map_page frame_b (verify)");
    assert_eq!(
        // SAFETY: `u64)` names the window/frame mapped or bounded above.
        unsafe { (R01D_TEST_VA as *const u64).read_volatile() },
        0xB22D_E002_B22D_E002
    );
    assert_eq!(
        R01D_TEST_BAD_READ_MASK.load(Ordering::Acquire),
        0,
        "[R01D] stale translation survived remote invalidation"
    );
    assert_eq!(
        R01D_TEST_READ_MASK.load(Ordering::Acquire) & remote_mask,
        remote_mask,
        "[R01D] a remote CPU missed the new translation"
    );
    crate::serial_println!("[R01D] stale translation eliminated");

    R01D_TEST_DUPLICATE_MASK.store(0, Ordering::Release);
    R01D_TEST_PHASE.store(R01D_DUPLICATE, Ordering::Release);
    vmm.map_page(test_va, frame_b, flags).expect("[R01D] map_page frame_b (duplicate)");
    assert_eq!(
        R01D_TEST_DUPLICATE_MASK.load(Ordering::Acquire) & remote_mask,
        remote_mask,
        "[R01D] duplicate ACK was not contained on every remote CPU"
    );
    #[cfg(feature = "r02b-i1-logical-topology")]
    // SAFETY: callee contract -- IPI via the mapped LAPIC window.
    unsafe {
        send_tlb_shootdown_ipi(
            crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId::try_new(3)
                .expect("R01D fixture AP3 is inside the fixed logical profile"),
        )
        .expect("R01D fixture target must resolve in the frozen topology");
    }
    #[cfg(not(feature = "r02b-i1-logical-topology"))]
    // SAFETY: callee contract -- IPI via the mapped LAPIC window.
    unsafe {
        send_tlb_shootdown_ipi(3);
    }
    for _ in 0..100_000 {
        core::hint::spin_loop();
    }
    assert!(
        R01D_TEST_STALE_IPIS.load(Ordering::Acquire) != 0,
        "[R01D] stale completed-request IPI was not contained"
    );
    crate::serial_println!("[R01D] duplicate and stale acknowledgments contained");

    R01D_TEST_PHASE.store(0, Ordering::Release);
    let unmapped = vmm.unmap_page(test_va).expect("[R01D] fixture final unmap");
    assert_eq!(unmapped, frame_b);
    drop(vmm);
    for f in [frame_a, frame_b] {
        if let Err(err) = crate::mm::pmm::PMM.lock().free(f, 0) {
            crate::serial_println!("[R01D] fixture free refused: {:?}", err);
        }
    }
    crate::serial_println!(
        "[R01D] fixture reclaim occurred after acknowledged completion root={:#x}",
        root.as_u64()
    );

    run_r01d_concurrent_unmap_smoke(root, flags);
}

#[cfg(feature = "r01d-tlb-ack")]
fn run_r01d_concurrent_unmap_smoke(root: PhysAddr, flags: crate::mm::vmm::PageFlags) {
    use crate::mm::vmm::VMM;

    let bsp_frame = crate::mm::pmm::PMM
        .lock()
        .allocate(0)
        .expect("[R01D] BSP concurrent frame allocation");
    let ap3_frame = crate::mm::pmm::PMM
        .lock()
        .allocate(0)
        .expect("[R01D] AP3 concurrent frame allocation");
    {
        let mut vmm = VMM.lock();
        assert!(
            vmm.translate(VirtAddr::new(R01D_CONCURRENT_BSP_VA))
                .is_none()
        );
        assert!(
            vmm.translate(VirtAddr::new(R01D_CONCURRENT_AP3_VA))
                .is_none()
        );
        vmm.map_page(VirtAddr::new(R01D_CONCURRENT_BSP_VA), bsp_frame, flags)
            .expect("[R01D] map_page bsp");
        vmm.map_page(VirtAddr::new(R01D_CONCURRENT_AP3_VA), ap3_frame, flags)
            .expect("[R01D] map_page ap3");
    }

    R01D_CONCURRENT_AP3_READY.store(false, Ordering::Release);
    R01D_CONCURRENT_BSP_EDIT_LOCKED.store(false, Ordering::Release);
    R01D_CONCURRENT_AP3_ATTEMPTED.store(false, Ordering::Release);
    R01D_CONCURRENT_AP3_DONE.store(false, Ordering::Release);
    R01D_CONCURRENT_AP3_FRAME.store(0, Ordering::Release);
    R01D_CONCURRENT_ARMED.store(true, Ordering::Release);
    // AP3 can be halted in its idle loop.  The existing PULL_TASK IPI wakes
    // it and returns to the idle loop without invoking `yield_now` on a
    // scheduler context that has no runnable TCB.
    // SAFETY: callee contract -- IPI via the mapped LAPIC window.
    let pull_sent = unsafe {
        crate::arch::x86_64::smp::send_pull_task_ipi(
            crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId::try_new(3)
                .expect("AP3 is inside the fixed logical profile"),
        )
    };
    if pull_sent.is_err() {
        // Same policy as the scheduler caller: count the lost delivery;
        // the READY assert below is the real gate for this fixture.
        crate::sched::scheduler::DROPPED_PULL_REQUESTS.fetch_add(1, Ordering::Relaxed);
    }
    for _ in 0..TLB_ACK_SPIN_LIMIT {
        if R01D_CONCURRENT_AP3_READY.load(Ordering::Acquire) {
            break;
        }
        core::hint::spin_loop();
    }
    assert!(
        R01D_CONCURRENT_AP3_READY.load(Ordering::Acquire),
        "[R01D] AP3 worker did not arm"
    );

    let mut bsp_vmm = crate::mm::vmm::PageTableManager::new_for_process(root);
    let observed_bsp = bsp_vmm
        .unmap_page(VirtAddr::new(R01D_CONCURRENT_BSP_VA))
        .expect("[R01D] BSP concurrent fixture mapping missing");
    for _ in 0..TLB_ACK_SPIN_LIMIT {
        if R01D_CONCURRENT_AP3_DONE.load(Ordering::Acquire) {
            break;
        }
        core::hint::spin_loop();
    }
    R01D_CONCURRENT_ARMED.store(false, Ordering::Release);
    assert!(
        R01D_CONCURRENT_AP3_ATTEMPTED.load(Ordering::Acquire),
        "[R01D] AP3 did not contend for the edit lock"
    );
    assert!(
        R01D_CONCURRENT_AP3_DONE.load(Ordering::Acquire),
        "[R01D] AP3 unmap did not complete"
    );
    assert_eq!(observed_bsp, bsp_frame);
    assert_eq!(
        R01D_CONCURRENT_AP3_FRAME.load(Ordering::Acquire),
        ap3_frame.as_u64()
    );
    for f in [bsp_frame, ap3_frame] {
        if let Err(err) = crate::mm::pmm::PMM.lock().free(f, 0) {
            crate::serial_println!("[R01D] fixture free refused: {:?}", err);
        }
    }
    crate::serial_println!("[R01D] concurrent requests serialized safely");
    crate::serial_println!("[R01D] all TLB acknowledgment tests passed");
}

/// A separate, intentionally terminal fault-injection boot.  It changes no
/// mapping and frees no frame: AP3 withholds its ACK, the coordinator enters
/// TimedOut, the marker is emitted, and the kernel halts rather than resuming
/// with an unproven global revocation.
#[cfg(feature = "r01d-tlb-ack-timeout")]
pub fn run_r01d_timeout_smoke() -> ! {
    let ap3 = 3usize;
    assert!(
        ONLINE_TLB_CPUS.load(Ordering::Acquire) & (1 << ap3) != 0,
        "[R01D] timeout fixture requires AP3"
    );
    R01D_TEST_WITHHOLD_CPU.store(ap3 as u64, Ordering::Release);
    let result = flush_vspace_invalidations_batched(
        crate::mm::vmm::active_pml4(),
        &[VirtAddr::new(R01D_TEST_VA)],
        ShootdownOperation::Unmap,
    );
    R01D_TEST_WITHHOLD_CPU.store(u64::MAX, Ordering::Release);
    match result {
        Err(TlbShootdownError::TimedOut {
            target_mask,
            acknowledged_mask,
            ..
        }) if target_mask & (1 << ap3) != 0 && acknowledged_mask & (1 << ap3) == 0 => {
            crate::serial_println!("[R01D] timeout prevented unsafe reclamation");
            panic!("[R01D] controlled timeout leaves reclamation forbidden; halting by contract");
        }
        other => panic!("[R01D] timeout fixture produced unsafe result: {:?}", other),
    }
}

#[cfg(feature = "r01d-tlb-ack")]
fn r01d_trace(event: &str, id: u64, vspace: PhysAddr, cpu: usize, mask: u64) {
    if R01D_TEST_PHASE.load(Ordering::Acquire) == 0 {
        return;
    }
    crate::serial_println!(
        "[R01D] {} sequence={} shootdown_id={} vspace_id={:#x} generation={} initiator_or_target_cpu={} target_mask={:#x} ack_mask={:#x} va={:#x} op={}",
        event,
        id,
        id,
        vspace.as_u64(),
        id,
        cpu,
        REQUEST_TARGET_MASK.load(Ordering::Acquire),
        mask,
        REQUEST_VIRTUAL_ADDRESS.load(Ordering::Acquire),
        REQUEST_OPERATION.load(Ordering::Acquire)
    );
}

#[cfg(not(feature = "r01d-tlb-ack"))]
#[inline]
fn r01d_trace(_event: &str, _id: u64, _vspace: PhysAddr, _cpu: usize, _mask: u64) {}
