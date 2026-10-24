//! llm_agent SMP worker start handshake (hark/fpu-followups task 2).
//!
//! `llm_agent/src/worker_start.rs` is `#[path]`-mounted (lib.rs). The
//! give-up bound is kernel-timer time (expired `wait_timeout` slices),
//! never a count of master yields; early wakes are bounded separately;
//! an abandoned or uncounted worker parks instead of running jobs
//! (f644e47fa invariant). Source gates pin the wiring in main.rs.

use crate::llm_worker_start_policy::*;

#[test]
fn ready_bits_disjoint_from_done_bits() {
    for w in 0..3usize {
        let done = 1u64 << w;
        assert_eq!(ready_signal_bit(w) & done, 0);
        assert_eq!(ready_signal_bit(w) & 0xFFFF_FFFF, 0);
    }
    assert_ne!(ready_signal_bit(0), ready_signal_bit(1));
}

#[test]
fn classify_matches_kernel_error_codes() {
    assert_eq!(classify_wait(SYS_ERR_IPC_TIMEOUT), WaitReturn::TimedOut);
    assert_eq!(classify_wait(SYS_ERR_TIMER_EXHAUSTED), WaitReturn::Refused);
    assert_eq!(classify_wait(u64::MAX), WaitReturn::Refused);
    assert_eq!(classify_wait(0), WaitReturn::Woke);
    assert_eq!(classify_wait(ready_signal_bit(2)), WaitReturn::Woke);
    let abi = std::fs::read_to_string(format!(
        "{}/../../../shared/src/syscall_abi.rs",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    assert!(abi.contains("pub const SYS_ERR_IPC_TIMEOUT: u64 = u64::MAX - 1;"));
    assert!(abi.contains("pub const SYS_ERR_TIMER_EXHAUSTED: u64 = u64::MAX - 11;"));
}

#[test]
fn budget_is_time_not_wakeups() {
    // Exactly START_WAIT_SLICES expired slices exhaust the budget,
    // regardless of how many early wakes are interleaved (below the
    // early-wake cap).
    let mut b = StartBudget::new();
    for i in 1..=START_WAIT_SLICES {
        for _ in 0..10 {
            assert!(b.charge(WaitReturn::Woke));
        }
        let cont = b.charge(WaitReturn::TimedOut);
        assert_eq!(cont, i < START_WAIT_SLICES, "slice {i}");
    }
    assert!(START_WAIT_SLICES as u64 * START_WAIT_SLICE_US >= 5_000_000, "≥5 s per worker");
}

#[test]
fn early_wakes_and_refusals_are_bounded() {
    let mut b = StartBudget::new();
    let mut n = 0u32;
    while b.charge(if n % 2 == 0 { WaitReturn::Woke } else { WaitReturn::Refused }) {
        n += 1;
        assert!(n <= START_WAIT_MAX_EARLY_WAKES, "unbounded loop");
    }
    assert_eq!(n + 1, START_WAIT_MAX_EARLY_WAKES);
}

#[test]
fn abandoned_or_uncounted_worker_parks() {
    // 3 workers, worker 1 abandoned -> active = 1.
    let abandoned = 1u64 << 1;
    assert!(!worker_must_park(0, abandoned, 1));
    assert!(worker_must_park(1, abandoned, 1));
    assert!(worker_must_park(2, abandoned, 1), "never-started index >= active");
    // Abandoned bit wins even if a (hypothetical) active count covered it.
    assert!(worker_must_park(1, abandoned, 3));
    assert!(!worker_must_park(2, 0, 3));
    assert!(worker_must_park(70, 0, 3));
}

#[test]
fn source_gate_main_wiring() {
    let src = std::fs::read_to_string(format!(
        "{}/../../../llm_agent/src/main.rs",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    assert!(!src.contains("for _ in 0..1024"), "yield-count start budget must not return");
    assert!(src.contains("if !wait_worker_ready(worker)"));
    // Abandon mark precedes the give-up break (published before any job).
    let w = src.find("if !wait_worker_ready(worker)").unwrap();
    let tail = &src[w..w + 400];
    let mark = tail.find("WORKER_ABANDONED_BITS.fetch_or").expect("abandon mark");
    let brk = tail.find("break;").expect("break");
    assert!(mark < brk);
    assert!(src.contains("wait_timeout(\n            CHILD_CSPACE_LLM_WORKER_DONE_NOTIF_SLOT,"));
    // Worker: READY bit, then the wake signal, both before its start wait.
    let entry = src.find("extern \"C\" fn microtensor_worker_entry").unwrap();
    let body = &src[entry..];
    let ready = body.find("WORKER_READY_BITS.fetch_or").unwrap();
    let sig = body.find("ready_signal_bit(worker_idx)").unwrap();
    let start_wait = body.find("let _ = wait(start_notif);").unwrap();
    assert!(ready < sig && sig < start_wait);
    // f644e47fa invariant, now via the park policy, before running a job.
    let park = body.find("worker_start::worker_must_park(").unwrap();
    let job = body.find("process_worker_job(worker_idx)").unwrap();
    assert!(park < job);
}
