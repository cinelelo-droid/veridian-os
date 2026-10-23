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
#[cfg(feature = "r01d-tlb-ack")]
use core::sync::atomic::AtomicBool;
use core::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use crate::irqmutex::IrqMutex as Mutex;

/// There are four scheduler queues.  Do not widen this through the TLB path.
pub const MAX_ONLINE_TLB_CPUS: usize = 4;
pub const ONLINE_TLB_CPU_MASK: u64 = (1u64 << MAX_ONLINE_TLB_CPUS) - 1;
/// LANE-06: the shootdown vector must sit ABOVE PULL_TASK (252) in the
/// APIC's fixed-priority arbitration. When it was 251, a target CPU under
/// a sustained pull-task flood kept a pending 251 parked in IRR — every
/// arbitration picked a fresh higher-priority 252 over it, so the handler
/// never ran and all four bounded retry rounds timed out with the same
/// missing bit (live `-smp 4` evidence: `SYS_FRAME_MAP` rolled back,
/// `TimedOut { target_mask: 10, acknowledged_mask: 8 }`, i.e. cpu1
/// starved across every round while its threads kept dispatching).
/// 253 leaves only the unused 254 and the LAPIC spurious vector 255 above
/// it, neither of which is sent as a fixed IPI.
const TLB_IPI_VECTOR: u32 = 253;
const TLB_ACK_SPIN_LIMIT: usize = 2_000_000;
/// LANE-06: hard bound for the progress-adaptive ACK wait in
/// `flush_vspace_invalidations_once` — a round where the mask keeps
/// growing without completing still fails closed inside ~8x the legacy
/// window (a genuinely dead target never acks, so it exits on
/// `since_progress` far earlier).
const TLB_ACK_HARD_LIMIT: usize = TLB_ACK_SPIN_LIMIT * 8;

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
static TLB_COORDINATOR: Mutex<()> = Mutex::new(());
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

/// LANE-09 probe VA in the same scratch region the R0.1D fixtures use —
/// its own page so the probe profile can run without r01d-tlb-ack.
#[cfg(feature = "lane09-map-shootdown-probe")]
const LANE09_PROBE_VA: u64 = 0xFFFF_FF00_4000_5000;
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
#[cfg(any(feature = "r01d-tlb-ack-timeout", feature = "lane09-map-shootdown-probe"))]
static R01D_TEST_WITHHOLD_CPU: AtomicU64 = AtomicU64::new(u64::MAX);

/// Read the raw hardware APIC identity; it is never an array index.
pub fn current_apic_id() -> u32 {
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

#[cfg(not(feature = "r02b-i1-logical-topology"))]
pub fn current_cpu_index() -> usize {
    current_apic_id() as usize
}

/// Register an initialized scheduler CPU by its fixed array index.
fn register_online_cpu_index(cpu: usize, pml4: PhysAddr) -> Result<(), TlbShootdownError> {
    let bit = cpu_bit(cpu).ok_or(TlbShootdownError::UnsupportedCpu)?;
    ACTIVE_VSPACES[cpu].store(pml4.as_u64(), Ordering::Release);
    PENDING_VSPACES[cpu].store(0, Ordering::Release);
    ONLINE_TLB_CPUS.fetch_or(bit, Ordering::Release);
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

/// Legacy registration API retained only while the logical-topology feature is
/// disabled.
#[cfg(not(feature = "r02b-i1-logical-topology"))]
pub fn register_online_cpu(cpu: usize, pml4: PhysAddr) -> Result<(), TlbShootdownError> {
    register_online_cpu_index(cpu, pml4)
}

/// Announce the CR3 a CPU is about to install.  The caller must follow this
/// with `publish_active_vspace` after the architectural CR3 write.
pub fn publish_pending_vspace(cpu: usize, pml4: PhysAddr) {
    if cpu < MAX_TRACKED_CPUS {
        PENDING_VSPACES[cpu].store(pml4.as_u64(), Ordering::Release);
    }
}

/// Update the active-CR3 record after a completed CR3 switch.
pub fn publish_active_vspace(cpu: usize, pml4: PhysAddr) {
    if cpu < MAX_TRACKED_CPUS {
        ACTIVE_VSPACES[cpu].store(pml4.as_u64(), Ordering::Release);
        PENDING_VSPACES[cpu].store(0, Ordering::Release);
    }
}

/// Synchronize a CPU's record at a safe syscall entry, clearing any pending
/// fast-path hand-off that already completed in assembly.
pub fn synchronize_current_vspace(cpu: usize) {
    if cpu >= MAX_TRACKED_CPUS {
        return;
    }
    let cr3: u64;
    unsafe {
        core::arch::asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack));
    }
    publish_active_vspace(cpu, PhysAddr::new(cr3 & 0x000F_FFFF_FFFF_F000));
}

/// Send a TLB shootdown IPI to an already-resolved xAPIC destination.
#[cfg(not(feature = "r02b-i1-logical-topology"))]
unsafe fn send_tlb_shootdown_ipi_apic(apic_id: u8) {
    let lapic = (LAPIC_BASE + crate::mm::address::DIRECT_MAP_OFFSET) as *mut u32;
    unsafe {
        while lapic.add(0x300 / 4).read_volatile() & (1 << 12) != 0 {}
        lapic.add(0x310 / 4).write_volatile((apic_id as u32) << 24);
        // ICR: Fixed delivery (mode 000b) + Level ASSERT (bit 14). The SDM
        // requires Level=1 for fixed-mode sends — level=0 is INIT-deassert
        // semantics and undefined here; real silicon may treat it as a
        // no-op. QEMU's apic tolerates it (the vector did deliver ~10.7k
        // times), but this write diverged from every other IPI sender in
        // the tree (pull 0x40FC, preempt 0x40FA, logical path
        // 0x4000|vector all assert level) and from the architecture — now
        // it asserts, matching them.
        lapic
            .add(0x300 / 4)
            .write_volatile(0x0000_4000 | TLB_IPI_VECTOR);
    }
}

/// Send a TLB shootdown IPI to an xAPIC destination using the NMI delivery
/// mode. NMI bypasses EFLAGS.IF, so a target parked in an interrupt-masked
/// kernel hold (or any state where a fixed-priority vector cannot win
/// arbitration) still runs `handle_tlb_shootdown_ipi` and lands its ACK bit.
/// Used only as a bounded escalation after the fixed-IPI window expires —
/// see `flush_vspace_invalidations_once`.
#[cfg(not(feature = "r02b-i1-logical-topology"))]
unsafe fn send_tlb_shootdown_nmi_apic(apic_id: u8) {
    let lapic = (LAPIC_BASE + crate::mm::address::DIRECT_MAP_OFFSET) as *mut u32;
    unsafe {
        while lapic.add(0x300 / 4).read_volatile() & (1 << 12) != 0 {}
        lapic.add(0x310 / 4).write_volatile((apic_id as u32) << 24);
        // ICR: delivery mode NMI (100b at bits 8-10) + level assert (bit 14).
        lapic.add(0x300 / 4).write_volatile(0x0000_4400);
    }
}

/// Send a shootdown to a logical CPU.  APIC identity is resolved only at the
/// architectural IPI boundary in `smp::send_ipi_to_logical`.
#[cfg(feature = "r02b-i1-logical-topology")]
pub unsafe fn send_tlb_shootdown_ipi(
    logical: crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId,
) -> Result<(), TlbShootdownError> {
    unsafe { crate::arch::x86_64::smp::send_ipi_to_logical(logical, TLB_IPI_VECTOR as u8) }
        .map_err(|_| TlbShootdownError::UnsupportedCpu)
}

/// Legacy raw-APIC shootdown API, unavailable when logical topology is active.
#[cfg(not(feature = "r02b-i1-logical-topology"))]
pub unsafe fn send_tlb_shootdown_ipi(apic_id: u8) {
    unsafe { send_tlb_shootdown_ipi_apic(apic_id) }
}

/// NMI-mode shootdown to a raw xAPIC destination (legacy path).
#[cfg(not(feature = "r02b-i1-logical-topology"))]
unsafe fn send_tlb_shootdown_nmi(apic_id: u8) {
    unsafe { send_tlb_shootdown_nmi_apic(apic_id) }
}

/// NMI-mode shootdown to a logical CPU (frozen-topology path).
#[cfg(feature = "r02b-i1-logical-topology")]
unsafe fn send_tlb_shootdown_nmi(
    logical: crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId,
) {
    unsafe {
        crate::arch::x86_64::smp::send_nmi_to_logical(logical)
            .expect("TLB NMI target must resolve in the frozen topology");
    }
}

/// LANE-06 shootdown starvation fix: total publish+IPI attempts before a
/// transient target starvation is reported as `TimedOut`. Every IRQ-off
/// hold in the kernel is contract-bounded (IrqMutex sections are queue
/// mutations / bounded waits — a waiter parked with IF=0 *becomes*
/// schedulable-for-IPI as soon as its lock lands), so a missed ACK window
/// is transient by construction. One attempt can still be lost to a
/// contended `PAGE_TABLE_EDIT_LOCK`/`CAP_SPACE`/serial hold or to a TCG
/// host-scheduling gap, so the flush retries a bounded number of times —
/// each attempt re-publishes under a fresh request id, drops the
/// coordinator between rounds, and still fails closed if a target is
/// genuinely wedged (a real deadlock outlasts every attempt).
const MAX_SHOOTDOWN_ATTEMPTS: usize = 4;

/// The acknowledged replacement for the previous fire-and-forget shootdown.
/// A successful return authorizes callers to reclaim a removed leaf frame.
///
/// LANE-06: the entry point is now a bounded retry loop over
/// `flush_vspace_invalidations_once`. Retrying is the *root* fix for the
/// live `-smp 4` spawn failures (`SYS_FRAME_MAP` rolled back on
/// `TimedOut { target_mask: 14, acknowledged_mask: 10 }`): the starved
/// CPU was parked on an IRQ-off lock wait whose hold is bounded, so a
/// fresh round lands its ACK as soon as the wait ends — while a real
/// deadlock still exhausts the bound and refuses the reclaim.
pub fn flush_vspace_invalidations_batched(
    pml4: PhysAddr,
    pages: &[VirtAddr],
    operation: ShootdownOperation,
) -> Result<(), TlbShootdownError> {
    let mut attempt = 0usize;
    loop {
        match flush_vspace_invalidations_once(pml4, pages, operation) {
            Err(TlbShootdownError::TimedOut { .. })
                if attempt + 1 < MAX_SHOOTDOWN_ATTEMPTS =>
            {
                attempt += 1;
            }
            result => return result,
        }
    }
}

/// One publish → IPI → wait-for-ACKs round; see
/// `flush_vspace_invalidations_batched` for the retry contract.
fn flush_vspace_invalidations_once(
    pml4: PhysAddr,
    pages: &[VirtAddr],
    operation: ShootdownOperation,
) -> Result<(), TlbShootdownError> {
    if pages.is_empty() {
        return Ok(());
    }
    let initiator = current_cpu_index();
    let local_bit = cpu_bit(initiator).ok_or(TlbShootdownError::UnsupportedCpu)?;
    // The coordinator wait is interruptible: IrqMutex::lock masks IF only
    // once the lock lands (lane-06 fix in irqmutex.rs), so a CPU parked
    // here still services a TLB_IPI_VECTOR aimed at it instead of
    // deterministically timing out the in-flight request. The HOLDER
    // keeps IF=0 across its window by design — that bound is what makes
    // every wait finite.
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

    let id = next_nonzero_id();
    REQUEST_ID.store(id, Ordering::Relaxed);
    REQUEST_VSPACE.store(pml4.as_u64(), Ordering::Relaxed);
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
    r01d_trace("TLB_PUBLISH", id, pml4, initiator, target_mask);

    for cpu in 0..MAX_ONLINE_TLB_CPUS {
        let bit = 1u64 << cpu;
        if cpu != initiator && target_mask & bit != 0 {
            r01d_trace("TLB_IPI_SEND", id, pml4, cpu, target_mask);
            #[cfg(feature = "r02b-i1-logical-topology")]
            {
                let logical =
                    crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId::try_new(cpu as u8)
                        .expect("TLB target mask must contain only logical CPU IDs");
                unsafe { send_tlb_shootdown_ipi(logical) }?;
            }
            #[cfg(not(feature = "r02b-i1-logical-topology"))]
            unsafe {
                send_tlb_shootdown_ipi(cpu as u8)
            };
        }
    }

    REQUEST_STATE.store(ShootdownState::IpisSent as u8, Ordering::Release);
    acknowledge_local(id, initiator, target_mask);
    r01d_trace(
        "TLB_LOCAL_INVALIDATE",
        id,
        pml4,
        initiator,
        ACKNOWLEDGED_MASK.load(Ordering::Acquire),
    );
    REQUEST_STATE.store(ShootdownState::WaitingForAcks as u8, Ordering::Release);

    // LANE-06 progress-adaptive ACK window. Under -smp 4 the scripted
    // battery generates a sustained IPI storm (live gate evidence:
    // ~45k vector-252 PULL_TASK + ~10k vector-253 TLB services in one
    // run, ~55 IPI/s): a target sitting in back-to-back IRQ handlers
    // (IF=0 throughout) keeps its TLB bit pending in the IRR past the fixed
    // window — three runs all timed out `target_mask=14, ack=10`, i.e.
    // the same busiest CPU (cpu2) missing every round. The handler
    // itself is atomic-only and lands eventually; the failure is purely
    // the window being shorter than the IPI backlog. So: any newly
    // acked bit resets the no-progress budget (a busy-but-live target
    // always lands), while the hard cap keeps a genuinely dead CPU
    // bounded. Acks can only ever belong to THIS round —
    // `acknowledge_local` rejects a handler whose captured id predates
    // the current publish — so mask growth is honest progress.
    let mut last_ack = ACKNOWLEDGED_MASK.load(Ordering::Acquire);
    let mut since_progress = 0usize;
    let mut total_spins = 0usize;
    loop {
        let acknowledged = ACKNOWLEDGED_MASK.load(Ordering::Acquire);
        if acknowledged == target_mask && ACK_FOR_ID.load(Ordering::Acquire) == id {
            // Release the coordinator BEFORE the THREADS sweep: a concurrent
            // delete_thread holds a THREADS lock while unmapping (THREADS ->
            // TLB_COORDINATOR); taking THREADS under the coordinator would
            // close an AB-BA cycle and deadlock both CPUs.
            drop(_serial);
            REQUEST_STATE.store(ShootdownState::Completed as u8, Ordering::Release);
            r01d_trace("TLB_COMPLETE", id, pml4, initiator, acknowledged);
            mark_inactive_threads_stale(pml4);
            return Ok(());
        }
        if acknowledged != last_ack {
            last_ack = acknowledged;
            since_progress = 0;
        } else {
            since_progress += 1;
        }
        total_spins += 1;
        if since_progress >= TLB_ACK_SPIN_LIMIT || total_spins >= TLB_ACK_HARD_LIMIT {
            break;
        }
        core::hint::spin_loop();
    }

    // LANE-06 NMI escalation: a target that never entered the handler for the
    // whole fixed-IPI window is either masked by a long IRQ-off kernel hold
    // (bounded — the IPI still pends in IRR) or the delivery itself lost the
    // race. Live `-smp 4` evidence: `SYS_FRAME_UNMAP` rolled back on
    // `TimedOut { target_mask: 10, acknowledged_mask: 8 }` with the missing
    // CPU's handler stage never reaching 1 while its threads kept
    // dispatching — a fixed IPI pended-but-never-serviced. NMI ignores IF
    // entirely, so one NMI per straggler either lands the ACK (proving the
    // hold was transient) or leaves the bit missing (a real wedge — the
    // caller still fails closed). The handler is atomic-only, so running it
    // inside a held-lock context on the target is safe.
    let missing = target_mask & !ACKNOWLEDGED_MASK.load(Ordering::Acquire);
    if missing != 0 {
        crate::serial_println!(
            "[TLB] fixed-IPI window expired: escalating id={} missing_mask={:#x} to NMI",
            id,
            missing
        );
        for cpu in 0..MAX_ONLINE_TLB_CPUS {
            let bit = 1u64 << cpu;
            if cpu != initiator && missing & bit != 0 {
                #[cfg(feature = "r02b-i1-logical-topology")]
                {
                    let logical =
                        crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId::try_new(cpu as u8)
                            .expect("TLB NMI target mask must contain only logical CPU IDs");
                    unsafe { send_tlb_shootdown_nmi(logical) };
                }
                #[cfg(not(feature = "r02b-i1-logical-topology"))]
                unsafe {
                    send_tlb_shootdown_nmi(cpu as u8)
                };
            }
        }
        // Bounded secondary window — an NMI lands on the next instruction
        // boundary, so a small fraction of the primary window suffices.
        let mut nmi_spins = 0usize;
        while nmi_spins < TLB_ACK_SPIN_LIMIT / 4 {
            let acknowledged = ACKNOWLEDGED_MASK.load(Ordering::Acquire);
            if acknowledged == target_mask && ACK_FOR_ID.load(Ordering::Acquire) == id {
                crate::serial_println!(
                    "[TLB] NMI escalation recovered id={} ack={:#x} after {} spins",
                    id,
                    acknowledged,
                    nmi_spins
                );
                drop(_serial);
                REQUEST_STATE.store(ShootdownState::Completed as u8, Ordering::Release);
                r01d_trace("TLB_COMPLETE", id, pml4, initiator, acknowledged);
                mark_inactive_threads_stale(pml4);
                return Ok(());
            }
            nmi_spins += 1;
            core::hint::spin_loop();
        }
    }

    let acknowledged = ACKNOWLEDGED_MASK.load(Ordering::Acquire);
    REQUEST_STATE.store(ShootdownState::TimedOut as u8, Ordering::Release);
    r01d_trace("TLB_TIMEOUT", id, pml4, initiator, acknowledged);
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
/// at most one bit for the request ID.  No lock or serial logging is used here,
/// so the body is also safe to run from the NMI escalation path
/// (`send_tlb_shootdown_nmi`) — it touches atomics and CR3 only.
///
/// Returns `true` when this CPU actually performed the invalidation + ack for
/// a live request — the NMI handler uses that to skip its fault-style print.
pub fn handle_tlb_shootdown_ipi() -> bool {
    #[cfg(feature = "lane06-irq-stack-probe")]
    crate::irq_probe::sample();
    let cpu = current_cpu_index();
    #[cfg(feature = "r01e-tcb-pf-diagnostic")]
    if cpu < MAX_ONLINE_TLB_CPUS {
        R01E_TLB_HANDLER_STAGE[cpu].store(1, Ordering::Relaxed);
    }
    let state = REQUEST_STATE.load(Ordering::Acquire);
    if state != ShootdownState::Published as u8
        && state != ShootdownState::IpisSent as u8
        && state != ShootdownState::WaitingForAcks as u8
    {
        #[cfg(feature = "r01d-tlb-ack")]
        R01D_TEST_STALE_IPIS.fetch_add(1, Ordering::Relaxed);
        return false;
    }
    let id = REQUEST_ID.load(Ordering::Acquire);
    let Some(bit) = cpu_bit(cpu) else { return false };
    let target_mask = REQUEST_TARGET_MASK.load(Ordering::Acquire);
    if target_mask & bit == 0 {
        return false;
    }
    #[cfg(feature = "r01e-tcb-pf-diagnostic")]
    if cpu < MAX_ONLINE_TLB_CPUS {
        R01E_TLB_HANDLER_STAGE[cpu].store(2, Ordering::Relaxed);
    }
    #[cfg(any(feature = "r01d-tlb-ack-timeout", feature = "lane09-map-shootdown-probe"))]
    if R01D_TEST_WITHHOLD_CPU.load(Ordering::Acquire) == cpu as u64 {
        return false;
    }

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
    true
}

fn local_invalidate(pages: &[VirtAddr]) {
    for &page in pages {
        unsafe {
            core::arch::asm!("invlpg [{}]", in(reg) page.as_u64(), options(nostack, preserves_flags));
        }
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
    unsafe {
        send_tlb_shootdown_ipi(
            crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId::try_new(3)
                .expect("R01D fixture AP3 is inside the fixed logical profile"),
        )
        .expect("R01D fixture target must resolve in the frozen topology");
    }
    #[cfg(not(feature = "r02b-i1-logical-topology"))]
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
    let _ = crate::mm::pmm::PMM.lock().free(frame_a, 0);
    let _ = crate::mm::pmm::PMM.lock().free(frame_b, 0);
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
    unsafe {
        crate::arch::x86_64::smp::send_pull_task_ipi(
            crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId::try_new(3)
                .expect("AP3 is inside the fixed logical profile"),
        )
    };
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
    let _ = crate::mm::pmm::PMM.lock().free(bsp_frame, 0);
    let _ = crate::mm::pmm::PMM.lock().free(ap3_frame, 0);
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

/// LANE-09 guest-reachable fix probe — a REAL post-map shootdown timeout
/// through `map_page` on the kernel VSpace (its CR3 is active on every
/// CPU, so AP3 lands in the target mask). AP3's ACK is withheld through
/// the same injection arm as `r01d-tlb-ack-timeout`. Pre-fix this path
/// panicked ("[TLB] map shootdown failed before mapping became
/// reclaimable"); post-fix it must return `MapError::ShootdownFailed`,
/// roll the leaf back, and keep booting. Emits an ordered [LANE09]
/// marker chain; non-terminal — the normal boot chain is the liveness
/// proof. `verdict=FAIL`-absence + verdict=PASS assert the outcome.
#[cfg(feature = "lane09-map-shootdown-probe")]
pub fn run_lane09_map_shootdown_probe() {
    let ap3 = 3usize;
    crate::serial_println!("[LANE09] map-shootdown: begin");
    if ONLINE_TLB_CPUS.load(Ordering::Acquire) & (1 << ap3) == 0 {
        crate::serial_println!("[LANE09] map-shootdown: AP3 offline; verdict=SKIP");
        return;
    }
    crate::serial_println!("[LANE09] map-shootdown: AP3-ACK-withhold armed");
    let frame = crate::mm::pmm::PMM
        .lock()
        .allocate(0)
        .expect("[LANE09] map-shootdown frame allocation");
    let va = VirtAddr::new(LANE09_PROBE_VA);
    let mut vmm = crate::mm::vmm::VMM.lock();
    debug_assert!(
        vmm.translate(va).is_none(),
        "[LANE09] probe VA must start unmapped"
    );
    R01D_TEST_WITHHOLD_CPU.store(ap3 as u64, Ordering::Release);
    let result = vmm.map_page(va, frame, crate::mm::vmm::PageFlags::KERNEL_DATA);
    R01D_TEST_WITHHOLD_CPU.store(u64::MAX, Ordering::Release);
    match result {
        Err(crate::mm::vmm::MapError::ShootdownFailed(TlbShootdownError::TimedOut {
            target_mask,
            ..
        })) if target_mask & (1 << ap3) != 0 => {
            crate::serial_println!(
                "[LANE09] map-shootdown: refused typed MapError.ShootdownFailed"
            );
            assert!(
                vmm.translate(va).is_none(),
                "[LANE09] map-shootdown refusal left a present PTE - rollback broken"
            );
            crate::serial_println!("[LANE09] map-shootdown: leaf rolled back");
        }
        other => panic!(
            "[LANE09] map-shootdown probe produced unsafe result: {:?}",
            other
        ),
    }
    drop(vmm);
    // `frame` is retained per the ShootdownFailed contract — AP3 may hold
    // a stale translation of the probe VA, so reclaiming is forbidden.
    crate::serial_println!("[LANE09] map-shootdown: frame retained per contract");
    crate::serial_println!("[LANE09] map-shootdown: verdict=PASS");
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
