//! # VM teardown doorbell — synchronous, acknowledged cross-CPU ops
//! (`kernel/src/vm_doorbell.rs`)
//!
//! Lane 04 / R0.5 §9.5+§9.6: when a `Vcpu`'s execution context was last
//! current on a CPU other than the teardown CPU — or a retired
//! `GuestMemory` root has stale translations on CPUs in the `Vm`'s
//! accumulated run-CPU history — the teardown must run a small, fixed
//! operation **on those remote CPUs** before the object may be freed:
//!
//! * [`DoorbellOp::Vmclear`] — §9.6 `VMCLEAR` of a named VMCS physical
//!   address (VMX only; the remote CPU must be in VMX operation — see
//!   [`crate::arch::x86_64::vmx::vmx_operation_on`]; a CPU that never
//!   entered VMX operation records an error bit and the initiator
//!   quarantines, never frees, the vCPU).
//! * [`DoorbellOp::Invept`] — §9.5 `INVEPT` of a named EPTP.  Legal on
//!   any CPU outside VMX non-root — the remote handler needs no VMXON
//!   bookkeeping.
//! * [`DoorbellOp::SvmAsidFlush`] — §9.5 ASID-scoped flush on AMD: the
//!   remote CPU lazily enables `EFER.SVME` + `VM_HSAVE_PA` and runs the
//!   one-instruction scrub-guest `VMRUN` (`TLB_CONTROL=1`) from
//!   [`crate::arch::x86_64::svm::scrub_asid_on_current_cpu`].
//! * [`DoorbellOp::RetireContext`] — hardware-free "quiesce execution
//!   context" record (the `ModelOnly` host-test seam and any future
//!   backend whose retirement needs no instruction).
//!
//! The coordinator is a deliberately separate copy of the `mm::tlb`
//! acknowledged-shootdown protocol — a VMCS/VMCB/EPTP request must never
//! ride the CR3-targeted shootdown request word.  Same invariants:
//! single in-flight request serialized by [`DOORBELL_COORDINATOR`],
//! request fields are atomics published with Release ordering, the IPI
//! handler observes Published/IpisSent/WaitingForAcks with Acquire,
//! acknowledgments are per-request-id bits (a late handler can never
//! satisfy a NEW request's mask), and the handler takes NO lock and
//! emits NO serial output — only the op dispatch itself touches
//! hardware state.  A timed-out or error-flagged request returns Err
//! and the caller follows the §9.5/§9.6 fail-closed rule: quarantine
//! (retain) the object rather than free it.

use core::sync::atomic::{AtomicU8, AtomicU64, Ordering};

use crate::irqmutex::IrqMutex as Mutex;

/// Doorbell IPI vector — sits beside the scheduler/TLB IPIs (250-252).
pub const VM_DOORBELL_VECTOR: u8 = 249;

/// Queue-bound: the teardown never targets more than the online set.
pub const MAX_DOORBELL_CPUS: usize = 4;
pub const DOORBELL_CPU_MASK: u64 = (1u64 << MAX_DOORBELL_CPUS) - 1;
const DOORBELL_ACK_SPIN_LIMIT: usize = 2_000_000;

/// The fixed operation vocabulary a doorbell request carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum DoorbellOp {
    /// §9.6 `VMCLEAR` of `arg0` = VMCS physical address.
    Vmclear = 1,
    /// §9.5 `INVEPT` of `arg0` = EPTP; `arg1` = [`crate::arch::x86_64::vmx::InveptType`]
    /// encoding (1 = single-context, 2 = all-context).
    Invept = 2,
    /// §9.5 AMD ASID flush of `arg0` = ASID (scrub-guest VMRUN with
    /// `TLB_CONTROL=1`).
    SvmAsidFlush = 3,
    /// Hardware-free execution-context quiesce (ModelOnly seam).
    RetireContext = 4,
}

impl DoorbellOp {
    fn from_u8(value: u8) -> Option<Self> {
        match value {
            1 => Some(Self::Vmclear),
            2 => Some(Self::Invept),
            3 => Some(Self::SvmAsidFlush),
            4 => Some(Self::RetireContext),
            _ => None,
        }
    }
}

/// Request lifecycle — mirrors `tlb_protocol::ShootdownState` but stays
/// a private copy: a doorbell request is not a TLB shootdown and must
/// never alias one's state word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum DoorbellState {
    Idle = 0,
    Preparing = 1,
    Published = 2,
    IpisSent = 3,
    WaitingForAcks = 4,
    Completed = 5,
    TimedOut = 6,
}

/// Why a doorbell request failed — the caller maps every variant to the
/// §9.5/§9.6 quarantine path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DoorbellError {
    /// A target CPU never acknowledged within the spin bound — the
    /// remote op may not have run; the object is quarantined.
    TimedOut {
        id: u64,
        target_mask: u64,
        acknowledged_mask: u64,
    },
    /// Every target acknowledged but at least one recorded an execution
    /// error (e.g. `VMCLEAR` on a CPU that never entered VMX operation).
    /// `error_mask` names the failing CPUs.
    RemoteError { id: u64, error_mask: u64 },
    /// The initiator's own CPU index could not be named.
    UnsupportedCpu,
}

/// Serializes initiators only.  IPI handlers never take this lock.
static DOORBELL_COORDINATOR: Mutex<()> = Mutex::new(());
static NEXT_REQUEST_ID: AtomicU64 = AtomicU64::new(0);
static REQUEST_ID: AtomicU64 = AtomicU64::new(0);
static REQUEST_OP: AtomicU8 = AtomicU8::new(0);
static REQUEST_ARG0: AtomicU64 = AtomicU64::new(0);
static REQUEST_ARG1: AtomicU64 = AtomicU64::new(0);
static REQUEST_TARGET_MASK: AtomicU64 = AtomicU64::new(0);
static REQUEST_INITIATOR: AtomicU64 = AtomicU64::new(0);
static ACKNOWLEDGED_MASK: AtomicU64 = AtomicU64::new(0);
/// Identity the current acknowledgment bits belong to — same stale-IPI
/// guard as `ACK_FOR_ID` in `mm::tlb`.
static ACK_FOR_ID: AtomicU64 = AtomicU64::new(0);
/// Per-CPU error bits for the current request (a handler that executed
/// but failed the op — e.g. VMCLEAR outside VMX operation).
static ERROR_MASK: AtomicU64 = AtomicU64::new(0);
static REQUEST_STATE: AtomicU8 = AtomicU8::new(DoorbellState::Idle as u8);

fn next_request_id() -> u64 {
    NEXT_REQUEST_ID.fetch_add(1, Ordering::Relaxed).wrapping_add(1)
}

/// Issue `op` on every CPU in `target_mask` — the initiator's own CPU
/// included — and block until each has acknowledged or the bound
/// expires.  Empty masks are a trivial `Ok(())`.  Success means the op
/// *executed* on every target (or the CPU was withheld/errored, in
/// which case `Err` pins the object into quarantine).
pub fn execute_on_cpus(
    op: DoorbellOp,
    arg0: u64,
    arg1: u64,
    target_mask: u64,
) -> Result<(), DoorbellError> {
    let target_mask = target_mask & DOORBELL_CPU_MASK;
    if target_mask == 0 {
        return Ok(());
    }
    let initiator = crate::mm::tlb::current_cpu_index();
    if initiator >= MAX_DOORBELL_CPUS {
        return Err(DoorbellError::UnsupportedCpu);
    }
    let initiator_bit = 1u64 << initiator;
    let _serial = DOORBELL_COORDINATOR.lock();

    let id = next_request_id();
    REQUEST_ID.store(id, Ordering::Relaxed);
    REQUEST_OP.store(op as u8, Ordering::Relaxed);
    REQUEST_ARG0.store(arg0, Ordering::Relaxed);
    REQUEST_ARG1.store(arg1, Ordering::Relaxed);
    REQUEST_TARGET_MASK.store(target_mask, Ordering::Relaxed);
    REQUEST_INITIATOR.store(initiator as u64, Ordering::Relaxed);
    ACKNOWLEDGED_MASK.store(0, Ordering::Relaxed);
    ERROR_MASK.store(0, Ordering::Relaxed);
    REQUEST_STATE.store(DoorbellState::Preparing as u8, Ordering::Relaxed);

    // Local service first — same code path as the remote handler,
    // before the request becomes observable to remote CPUs.
    REQUEST_STATE.store(DoorbellState::Published as u8, Ordering::Release);
    if target_mask & initiator_bit != 0 {
        serve_request_for(initiator);
    }

    for cpu in 0..MAX_DOORBELL_CPUS {
        let bit = 1u64 << cpu;
        if cpu != initiator && target_mask & bit != 0 {
            send_doorbell_ipi(cpu)?;
        }
    }
    REQUEST_STATE.store(DoorbellState::IpisSent as u8, Ordering::Release);
    REQUEST_STATE.store(DoorbellState::WaitingForAcks as u8, Ordering::Release);

    #[cfg(test)]
    {
        // Host-test seam: no IPI exists.  Drive each published target
        // through the same serve path the real handler takes — a CPU in
        // TEST_WITHHOLD simply never serves, so the initiator observes
        // the timed-out path; a CPU in TEST_FAIL records an error bit.
        for cpu in 0..MAX_DOORBELL_CPUS {
            let bit = 1u64 << cpu;
            if cpu != initiator && target_mask & bit != 0 {
                serve_request_for(cpu);
            }
        }
        let acknowledged = ACKNOWLEDGED_MASK.load(Ordering::Acquire);
        if acknowledged == target_mask && ACK_FOR_ID.load(Ordering::Acquire) == id {
            REQUEST_STATE.store(DoorbellState::Completed as u8, Ordering::Release);
            let errors = ERROR_MASK.load(Ordering::Acquire);
            if errors != 0 {
                return Err(DoorbellError::RemoteError { id, error_mask: errors });
            }
            return Ok(());
        }
        REQUEST_STATE.store(DoorbellState::TimedOut as u8, Ordering::Release);
        return Err(DoorbellError::TimedOut {
            id,
            target_mask,
            acknowledged_mask: acknowledged,
        });
    }

    #[cfg(not(test))]
    {
        for _ in 0..DOORBELL_ACK_SPIN_LIMIT {
            let acknowledged = ACKNOWLEDGED_MASK.load(Ordering::Acquire);
            if acknowledged == target_mask && ACK_FOR_ID.load(Ordering::Acquire) == id {
                REQUEST_STATE.store(DoorbellState::Completed as u8, Ordering::Release);
                let errors = ERROR_MASK.load(Ordering::Acquire);
                if errors != 0 {
                    return Err(DoorbellError::RemoteError { id, error_mask: errors });
                }
                return Ok(());
            }
            core::hint::spin_loop();
        }

        let acknowledged = ACKNOWLEDGED_MASK.load(Ordering::Acquire);
        REQUEST_STATE.store(DoorbellState::TimedOut as u8, Ordering::Release);
        Err(DoorbellError::TimedOut {
            id,
            target_mask,
            acknowledged_mask: acknowledged,
        })
    }
}

/// Shared serve path — the real IPI handler (`handle_vm_doorbell_ipi`)
/// and the host-test synchronous drive both execute this for one CPU.
/// Dispatch order: state gate → id/target check → op → ack/error bit.
/// NO lock, NO serial output — the op itself may take `PMM`-adjacent
/// locks only when it is documented IPI-safe (the SVM scrub performs
/// MSR writes + one VMRUN on pre-allocated pages).
fn serve_request_for(cpu: usize) {
    let state = REQUEST_STATE.load(Ordering::Acquire);
    if state != DoorbellState::Published as u8
        && state != DoorbellState::IpisSent as u8
        && state != DoorbellState::WaitingForAcks as u8
    {
        return;
    }
    let id = REQUEST_ID.load(Ordering::Acquire);
    if cpu >= MAX_DOORBELL_CPUS {
        return;
    }
    let bit = 1u64 << cpu;
    let target_mask = REQUEST_TARGET_MASK.load(Ordering::Acquire);
    if target_mask & bit == 0 {
        return;
    }
    #[cfg(test)]
    if TEST_WITHHOLD_CPU.with(|w| *w.borrow()) == cpu as u64 {
        return;
    }

    let op = DoorbellOp::from_u8(REQUEST_OP.load(Ordering::Acquire));
    let arg0 = REQUEST_ARG0.load(Ordering::Acquire);
    let arg1 = REQUEST_ARG1.load(Ordering::Acquire);
    match dispatch(cpu, op, arg0, arg1) {
        Ok(()) => {}
        Err(()) => {
            ERROR_MASK.fetch_or(bit, Ordering::AcqRel);
        }
    }
    // Acknowledge AFTER the dispatch outcome is recorded: a target that
    // failed still acks so the initiator can collect the error mask
    // instead of spinning to the timeout.
    ACK_FOR_ID.store(id, Ordering::Release);
    ACKNOWLEDGED_MASK.fetch_or(bit, Ordering::AcqRel);
}

/// IPI context entry — vector 249 (`idt.rs` dispatch).
pub fn handle_vm_doorbell_ipi() {
    serve_request_for(crate::mm::tlb::current_cpu_index());
}

/// The per-op execution.  Returns `Err(())` when the op could not run
/// on this CPU — the bit lands in `ERROR_MASK` and the initiator's
/// caller quarantines the object.
fn dispatch(_cpu: usize, op: Option<DoorbellOp>, arg0: u64, arg1: u64) -> Result<(), ()> {
    let Some(op) = op else { return Err(()) };

    #[cfg(test)]
    {
        TEST_OP_LOG.with(|log| {
            let _ = log.borrow_mut().push((_cpu as u8, op as u8, arg0, arg1));
        });
        if TEST_FAIL_OPS.with(|f| f.borrow().contains(&(op as u8))) {
            return Err(());
        }
        // RetireContext additionally records the retiring object arg so
        // host tests can pin "the remote CPU was asked about THIS VMCS".
        if op == DoorbellOp::RetireContext {
            return Ok(());
        }
        return Ok(());
    }

    #[cfg(not(test))]
    match op {
        DoorbellOp::Vmclear => {
            // §9.6 remote vmclear requires VMX operation on THIS cpu —
            // the honest lane04 boundary: only a CPU that already
            // executed VMXON (BSP today — `vmx_operation_on`) may run a
            // VMX instruction.  Any other CPU errors the request and the
            // initiator quarantines the vCPU rather than freeing a VMCS
            // that may still be current there.
            #[cfg(feature = "hypervisor-vmx")]
            {
                if !crate::arch::x86_64::vmx::vmx_operation_on(_cpu) {
                    return Err(());
                }
                return unsafe {
                    crate::arch::x86_64::vmx::vmclear_instruction(arg0).map_err(|_| ())
                };
            }
            #[cfg(not(feature = "hypervisor-vmx"))]
            return Err(());
        }
        DoorbellOp::Invept => {
            // INVEPT is legal outside VMX operation — no readiness gate.
            #[cfg(feature = "hypervisor-vmx")]
            {
                let ty = match arg1 {
                    1 => crate::arch::x86_64::vmx::InveptType::SingleContext,
                    2 => crate::arch::x86_64::vmx::InveptType::AllContext,
                    _ => return Err(()),
                };
                return unsafe {
                    crate::arch::x86_64::vmx::invept_instruction(ty, arg0).map_err(|_| ())
                };
            }
            #[cfg(not(feature = "hypervisor-vmx"))]
            return Err(());
        }
        DoorbellOp::SvmAsidFlush => {
            #[cfg(feature = "hypervisor-svm")]
            {
                return crate::arch::x86_64::svm::scrub_asid_on_current_cpu(arg0 as u32)
                    .map_err(|_| ());
            }
            #[cfg(not(feature = "hypervisor-svm"))]
            return Err(());
        }
        DoorbellOp::RetireContext => {
            // No hardware state to quiesce — the ModelOnly seam is a
            // request/ack protocol exercise only.
            Ok(())
        }
    }
}

/// Send the doorbell IPI to one logical CPU.
#[cfg(not(test))]
fn send_doorbell_ipi(cpu: usize) -> Result<(), DoorbellError> {
    #[cfg(feature = "r02b-i1-logical-topology")]
    {
        let logical = crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId::try_new(cpu as u8)
            .ok_or(DoorbellError::UnsupportedCpu)?;
        return unsafe {
            crate::arch::x86_64::smp::send_ipi_to_logical(logical, VM_DOORBELL_VECTOR)
                .map_err(|_| DoorbellError::UnsupportedCpu)
        };
    }
    #[cfg(not(feature = "r02b-i1-logical-topology"))]
    unsafe {
        let lapic = (0xFEE00000u64 + crate::mm::address::DIRECT_MAP_OFFSET) as *mut u32;
        while lapic.add(0x300 / 4).read_volatile() & (1 << 12) != 0 {}
        lapic.add(0x310 / 4).write_volatile((cpu as u32) << 24);
        lapic.add(0x300 / 4).write_volatile(VM_DOORBELL_VECTOR as u32);
    }
    Ok(())
}

// ─── Host-test seams (r01a-host mount) ──────────────────────────────────
//
// Under `cfg(test)` the module is compiled inside the std host harness:
// `send_doorbell_ipi` records instead of touching the LAPIC, and
// `execute_on_cpus` drives `serve_request_for` for every published
// target — `TEST_WITHHOLD_CPU`/`TEST_FAIL_OPS` reproduce the timeout /
/// remote-error outcomes.
#[cfg(test)]
thread_local! {
    static TEST_SENT_IPI: core::cell::RefCell<heapless::Vec<(u8, u8), 64>> =
        core::cell::RefCell::new(heapless::Vec::new());
    static TEST_OP_LOG: core::cell::RefCell<heapless::Vec<(u8, u8, u64, u64), 64>> =
        core::cell::RefCell::new(heapless::Vec::new());
    static TEST_WITHHOLD_CPU: core::cell::RefCell<u64> = core::cell::RefCell::new(u64::MAX);
    static TEST_FAIL_OPS: core::cell::RefCell<heapless::Vec<u8, 8>> =
        core::cell::RefCell::new(heapless::Vec::new());
}

#[cfg(test)]
fn send_doorbell_ipi(cpu: usize) -> Result<(), DoorbellError> {
    TEST_SENT_IPI.with(|s| {
        let _ = s.borrow_mut().push((cpu as u8, VM_DOORBELL_VECTOR));
    });
    Ok(())
}

#[cfg(test)]
pub mod test_seams {
    //! Synchronous doorbell drive + failure injection for host tests.
    use super::*;

    /// Reset all recorded state (call under the suite-wide TEST_LOCK).
    pub fn reset() {
        TEST_SENT_IPI.with(|s| s.borrow_mut().clear());
        TEST_OP_LOG.with(|l| l.borrow_mut().clear());
        TEST_WITHHOLD_CPU.with(|w| *w.borrow_mut() = u64::MAX);
        TEST_FAIL_OPS.with(|f| f.borrow_mut().clear());
    }

    /// Recorded IPI sends: (target cpu, vector).
    pub fn sent_ipis() -> heapless::Vec<(u8, u8), 64> {
        TEST_SENT_IPI.with(|s| s.borrow().clone())
    }

    /// Recorded remote executions: (cpu, op, arg0, arg1).
    pub fn op_log() -> heapless::Vec<(u8, u8, u64, u64), 64> {
        TEST_OP_LOG.with(|l| l.borrow().clone())
    }

    /// Withhold acknowledgment from `cpu` — the initiator observes the
    /// timed-out path (§9.5/§9.6 quarantine).
    pub fn withhold_cpu(cpu: u8) {
        TEST_WITHHOLD_CPU.with(|w| *w.borrow_mut() = cpu as u64);
    }

    /// Make the remote dispatch of `op` record an error bit.
    pub fn fail_op(op: DoorbellOp) {
        TEST_FAIL_OPS.with(|f| {
            let _ = f.borrow_mut().push(op as u8);
        });
    }
}
