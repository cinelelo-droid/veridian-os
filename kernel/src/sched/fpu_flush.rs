//! # Cross-core lazy-FPU flush (hark/fpu-ipi)
//!
//! Lazy FPU: a core keeps the last user thread's x87/SSE/AVX registers
//! live and records the owner in `CoreQueue::fpu_owner{,_gen}`; nothing is
//! saved on a context switch (CR0.TS is set and the next `#NM` swaps).
//! Before a thread's placement moves from core A to core B, A's registers
//! must be XSAVEd into the TCB — otherwise B XRSTORs a stale buffer and A
//! later XSAVEs its (old) registers over the thread's newer saved state.
//!
//! `scheduler::ensure_fpu_saved` does that locally when it runs on A. When
//! it runs elsewhere it used to fail closed (refuse the migration). This
//! module adds the remote leg: a synchronous, acknowledged request to A on
//! a dedicated IPI vector — the same publish/IPI/ack shape as
//! `mm::tlb` shootdowns and `vm_doorbell`, but a private copy (an FPU
//! flush must never ride the CR3 shootdown request word).
//!
//! Protocol:
//! * One request in flight system-wide (`FLUSH_COORD`); FPU migrations are
//!   rare and this keeps a requester from ever having to service a crossing
//!   request while it waits.
//! * Request word per target core: `seq << 16 | idx` (single atomic, so the
//!   handler never pairs an idx with a foreign seq). Ack word per core:
//!   `seq << 2 | result`; the requester accepts only its own seq.
//! * The handler (`handle_fpu_flush_ipi`, vector `FPU_FLUSH_VECTOR`, IF=0)
//!   takes `CORE_QUEUES[cpu]` then `THREADS[idx]` (the global order) with
//!   bounded `try_lock` spins — never an unbounded spin in IRQ context — and
//!   answers BUSY when it cannot get them. Its decision is
//!   `fpu_policy::flush_verdict`, computed from the record and the slot's
//!   live occupant only, so a late or abandoned request is harmless: it can
//!   only save the real owner's registers into the real owner's TCB (always
//!   correct) or drop a dead owner's record.
//! * The requester must hold no `CORE_QUEUES`/`THREADS` lock; the wait is
//!   bounded (re-sends the IPI per round) and a timeout reports failure, so
//!   callers keep the previous fail-closed behaviour (retain the source
//!   placement) instead of ever moving the thread with live remote state.

use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use crate::arch::x86_64::fpu_policy::{
    flush_ack_for, flush_ack_word, flush_request_decode, flush_request_word, flush_result,
    flush_verdict, FlushAction, FpuOwner, FLUSH_IDX_MASK, FLUSH_RES_BUSY, FLUSH_RES_DONE,
};
use crate::sched::placement::CORE_QUEUE_COUNT;
use crate::sched::scheduler::{CORE_QUEUES, MAX_THREADS, THREADS};

/// FPU flush IPI vector. Must sit ABOVE PULL_TASK (252) — a pull flood
/// parks lower vectors in IRR (see `mm::tlb::TLB_IPI_VECTOR`). 253 is the
/// TLB shootdown, 255 the LAPIC spurious vector; 254 was unused.
pub const FPU_FLUSH_VECTOR: u8 = 254;

const FLUSH_ACK_SPIN_PER_ROUND: usize = 200_000;
const FLUSH_ROUNDS: usize = 10;
const FLUSH_COORD_SPIN_LIMIT: usize = 2_000_000;
const HANDLER_LOCK_SPINS: usize = 100_000;

static FLUSH_COORD: AtomicBool = AtomicBool::new(false);
static FLUSH_SEQ: AtomicU64 = AtomicU64::new(0);
static FLUSH_REQ: [AtomicU64; CORE_QUEUE_COUNT] = [const { AtomicU64::new(0) }; CORE_QUEUE_COUNT];
static FLUSH_ACK: [AtomicU64; CORE_QUEUE_COUNT] = [const { AtomicU64::new(0) }; CORE_QUEUE_COUNT];

/// Diagnostics: completed remote flushes that saved state / answered busy
/// / timed out.
pub static FLUSH_SAVED: AtomicU64 = AtomicU64::new(0);
pub static FLUSH_BUSY: AtomicU64 = AtomicU64::new(0);
pub static FLUSH_TIMEOUTS: AtomicU64 = AtomicU64::new(0);
static FLUSH_LOGGED: AtomicU64 = AtomicU64::new(0);

/// Ask core `target` to XSAVE slot `idx`'s live FPU state into its TCB and
/// drop its ownership record. Returns `true` once `target` acknowledged
/// that nothing of `idx` is live in its registers any more.
///
/// Caller contract: holds no `CORE_QUEUES` / `THREADS` lock and is not on
/// `target` (the local case is `scheduler::ensure_fpu_saved`'s own path).
pub fn flush_remote(target: usize, idx: usize) -> bool {
    if target >= CORE_QUEUE_COUNT || idx >= MAX_THREADS || (idx as u64) > FLUSH_IDX_MASK {
        return false;
    }
    if target == crate::mm::tlb::current_cpu_index() {
        return false;
    }

    let mut spins = 0usize;
    while FLUSH_COORD
        .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
        .is_err()
    {
        spins += 1;
        if spins > FLUSH_COORD_SPIN_LIMIT {
            FLUSH_TIMEOUTS.fetch_add(1, Ordering::Relaxed);
            return false;
        }
        core::hint::spin_loop();
    }

    let seq = FLUSH_SEQ.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
    FLUSH_REQ[target].store(flush_request_word(seq, idx), Ordering::Release);

    let mut result = None;
    'rounds: for _ in 0..FLUSH_ROUNDS {
        unsafe {
            crate::arch::x86_64::smp::send_fpu_flush_ipi(
                crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId::try_new(target as u8)
                    .expect("FPU flush target must be a logical CPU"),
            );
        }
        for _ in 0..FLUSH_ACK_SPIN_PER_ROUND {
            if let Some(r) = flush_ack_for(FLUSH_ACK[target].load(Ordering::Acquire), seq) {
                result = Some(r);
                break 'rounds;
            }
            core::hint::spin_loop();
        }
    }
    FLUSH_COORD.store(false, Ordering::Release);

    let ok = match result {
        Some(FLUSH_RES_DONE) => true,
        Some(_) => {
            FLUSH_BUSY.fetch_add(1, Ordering::Relaxed);
            false
        }
        None => {
            FLUSH_TIMEOUTS.fetch_add(1, Ordering::Relaxed);
            false
        }
    };
    // One-shot boot-log evidence per outcome (requester context: no
    // scheduler lock held, so serial output is safe here — never in the
    // handler).
    let bit = if ok { 1 } else if result.is_some() { 2 } else { 4 };
    if FLUSH_LOGGED.fetch_or(bit, Ordering::Relaxed) & bit == 0 {
        crate::serial_println!(
            "[FPU] cross-core flush cpu{}->cpu{} slot={} result={} (saved={} busy={} timeouts={})",
            crate::mm::tlb::current_cpu_index(),
            target,
            idx,
            if ok { "done" } else if result.is_some() { "busy" } else { "timeout" },
            FLUSH_SAVED.load(Ordering::Relaxed),
            FLUSH_BUSY.load(Ordering::Relaxed),
            FLUSH_TIMEOUTS.load(Ordering::Relaxed),
        );
    }
    ok
}

/// IPI handler for `FPU_FLUSH_VECTOR`. Runs with IF=0 on the target core.
/// Takes no lock unboundedly and emits no serial output.
pub fn handle_fpu_flush_ipi() {
    let cpu = crate::mm::tlb::current_cpu_index();
    if cpu >= CORE_QUEUE_COUNT {
        return;
    }
    let (seq, idx) = flush_request_decode(FLUSH_REQ[cpu].load(Ordering::Acquire));
    if seq == 0 {
        return;
    }
    if flush_ack_for(FLUSH_ACK[cpu].load(Ordering::Acquire), seq).is_some() {
        return; // duplicate IPI for an answered request
    }
    let result = serve_flush(cpu, idx);
    FLUSH_ACK[cpu].store(flush_ack_word(seq, result), Ordering::Release);
}

fn serve_flush(cpu: usize, idx: usize) -> u64 {
    if idx >= MAX_THREADS {
        return FLUSH_RES_DONE;
    }
    let mut q = None;
    for _ in 0..HANDLER_LOCK_SPINS {
        if let Some(g) = CORE_QUEUES[cpu].try_lock() {
            q = Some(g);
            break;
        }
        core::hint::spin_loop();
    }
    let Some(mut q) = q else { return FLUSH_RES_BUSY };

    let record = q.fpu_owner.map(|i| FpuOwner { idx: i, generation: q.fpu_owner_gen });
    if record.map(|o| o.idx) != Some(idx) {
        return FLUSH_RES_DONE;
    }

    let mut t = None;
    for _ in 0..HANDLER_LOCK_SPINS {
        if let Some(g) = THREADS[idx].try_lock() {
            t = Some(g);
            break;
        }
        core::hint::spin_loop();
    }
    let Some(mut t) = t else { return FLUSH_RES_BUSY };

    let slot_generation = t.as_ref().map(|e| e.tcb.generation);
    let executing =
        q.current == Some(idx) || t.as_ref().map_or(false, |e| e.tcb.active_on_cpu.is_some());
    let action = flush_verdict(record, idx, slot_generation, executing);
    match action {
        FlushAction::SaveAndDrop => {
            if let Some(entry) = t.as_mut() {
                // The interrupted context is not the owner (the owner is
                // not executing), so TS is normally set; XSAVE with TS=1
                // would raise #NM in ring 0. Clear it for the save and set
                // it again unconditionally: after the record is dropped no
                // thread's state is live here, so the next FPU use on this
                // core must trap and load its own image.
                crate::arch::x86_64::context::clear_ts();
                unsafe {
                    crate::arch::x86_64::context::fpu_save_on(cpu, &mut entry.tcb.fpu_state);
                }
                crate::arch::x86_64::context::set_ts();
            }
            q.fpu_owner = None;
            FLUSH_SAVED.fetch_add(1, Ordering::Relaxed);
        }
        FlushAction::DropStale => {
            q.fpu_owner = None;
        }
        FlushAction::Done | FlushAction::Busy => {}
    }
    flush_result(action)
}
