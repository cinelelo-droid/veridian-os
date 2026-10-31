//! Lane-09 round-3 (memory-mm): the kernel-heap / Rust alloc-error path.
//!
//! Audit result this suite pins: the KERNEL links no `alloc` crate
//! (`extern crate alloc` commented out in `main.rs`; `mm/heap` module
//! removed) — every runtime structure is a fixed-capacity `heapless`
//! collection or a static array. The only Rust `alloc` heap in the system
//! is the USERLAND one: `libveridian::allocator` (`LockedHeap`) over a
//! loader-provisioned arena (AGENT_HEAP_BASE; 16 MiB llm / 2 MiB vision),
//! which never grows. Two surfaces therefore carry the whole class:
//!
//! 1. `#[alloc_error_handler]` in `libveridian` — a Box/Vec/String
//!    failure is a per-task panic. The task panic handlers print a fixed
//!    banner and ignore `PanicInfo`, so the handler must emit its own
//!    `[MM] heap alloc error size=.. align=..` marker over SYS_PRINT
//!    BEFORE panicking or the OOM is indistinguishable post-mortem.
//! 2. The kernel's bounded deadline book (`CORE_QUEUES[c].timer_queue`,
//!    `MAX_TIMERS` = `MAX_TIMERS` slots) — the heap-allocation analogue.
//!    A full queue used to degrade a requested bounded wait into an
//!    unbounded block. Now: stale-entry purge + retry, then a typed
//!    `SYS_ERR_TIMER_EXHAUSTED` refusal with the wait unlinked.
//!
//! Pure logic exercised here: the production purge predicate
//! (`placement::timer_event_is_live_for_purge`, mounted by the harness),
//! the userspace decimal writer (`libveridian/src/dec.rs`, mounted
//! below), and the structural argument that makes the residual refusal
//! unreachable (full queue => at least one stale event).

use std::collections::BTreeMap;

#[path = "../../../../libveridian/src/dec.rs"]
mod dec;

use crate::placement::timer_event_is_live_for_purge;

fn read_src(rel: &str) -> String {
    std::fs::read_to_string(format!("{}/../../../{}", env!("CARGO_MANIFEST_DIR"), rel))
        .unwrap_or_else(|e| panic!("read {rel}: {e}"))
        .replace("\r\n", "\n")
}

// ── predicate truth table ────────────────────────────────────────────────

/// The purge keeps exactly the events that can still fire a live wait:
/// armed deadline nonzero + value equality + not dying + still on this
/// core's tick domain. Every other combination drops.
#[test]
fn purge_predicate_truth_table() {
    // Live: armed, matching, alive, same core.
    assert!(timer_event_is_live_for_purge(1_000, 1_000, false, 0, 0));
    // A just-armed thread has not blocked yet — state is deliberately NOT
    // an input, so an armed-but-still-Running event survives the purge.
    // (Equality + owner is the whole authority.)
    assert!(timer_event_is_live_for_purge(u64::MAX, u64::MAX, false, 2, 2));

    // Stale classes:
    assert!(
        !timer_event_is_live_for_purge(0, 5, false, 0, 0),
        "cleared deadline (woken/consumed/begin_ipc_wait reset) => drop"
    );
    assert!(
        !timer_event_is_live_for_purge(2_000, 1_000, false, 0, 0),
        "re-armed wait shadows the old event's deadline value => drop"
    );
    assert!(
        !timer_event_is_live_for_purge(1_000, 1_000, true, 0, 0),
        "dying thread's wait is dead => drop"
    );
    assert!(
        !timer_event_is_live_for_purge(1_000, 1_000, false, 1, 0),
        "migrated+re-armed elsewhere: matching value on the wrong core => drop"
    );
    assert!(
        !timer_event_is_live_for_purge(1_000, 1_001, false, 0, 0),
        "value mismatch => drop"
    );
}

// ── the drain model ──────────────────────────────────────────────────────
//
// `purge_stale_timer_events` (kernel/src/sched/scheduler.rs) drains the
// BinaryHeap, keeps events the predicate calls live, and re-pushes them.
// The container is heapless on target; the host model re-runs the same
// drain/keep/reinsert shape over a Vec against a fabricated thread table.

/// Fabricated TCB state the predicate consumes: (ipc_deadline, dying,
/// assigned_cpu) per thread index.
struct TcbRow {
    armed_deadline: u64,
    dying: bool,
    assigned_cpu: usize,
}

/// Model of the production purge: returns the kept event list.
fn model_purge(
    events: &[(u64, usize)],
    threads: &BTreeMap<usize, TcbRow>,
    queue_cpu: usize,
) -> Vec<(u64, usize)> {
    let mut kept = Vec::new();
    for &(deadline, idx) in events {
        let live = threads
            .get(&idx)
            .map(|row| {
                timer_event_is_live_for_purge(
                    row.armed_deadline,
                    deadline,
                    row.dying,
                    row.assigned_cpu,
                    queue_cpu,
                )
            })
            .unwrap_or(false);
        if live {
            kept.push((deadline, idx));
        }
    }
    kept
}

#[test]
fn purge_drops_stale_and_keeps_live() {
    let mut threads = BTreeMap::new();
    threads.insert(
        4,
        TcbRow {
            armed_deadline: 1000,
            dying: false,
            assigned_cpu: 0,
        },
    );
    threads.insert(
        9,
        TcbRow {
            armed_deadline: 2222,
            dying: false,
            assigned_cpu: 0,
        },
    );
    // A recycled slot (entry absent) and a dying slot are both stale.
    threads.insert(
        20,
        TcbRow {
            armed_deadline: 777,
            dying: true,
            assigned_cpu: 0,
        },
    );
    // Migrated away: armed deadline lives on cpu 3's domain.
    threads.insert(
        30,
        TcbRow {
            armed_deadline: 4242,
            dying: false,
            assigned_cpu: 3,
        },
    );

    let events = vec![
        (1000u64, 4usize), // live — armed match
        (2222, 9),         // live
        (9999, 4),         // stale: value mismatch (re-armed shadow)
        (500, 99),         // stale: slot empty
        (777, 20),         // stale: dying
        (4242, 30),        // stale: armed on another core's domain
        (1000, 9),         // stale: matches 4's deadline, not 9's
    ];
    let kept = model_purge(&events, &threads, 0);
    assert_eq!(kept, vec![(1000u64, 4usize), (2222, 9usize)]);
}

/// The structural bound that makes the post-purge refusal unreachable
/// today: with `MAX_TIMERS >= MAX_THREADS` and one armed deadline per
/// thread, a queue at capacity for a thread that is NOT yet armed holds
/// at most `MAX_THREADS - 1` live events — at least one entry is stale
/// and the purge frees a slot. Modelled exhaustively at small numbers.
#[test]
fn full_queue_always_contains_a_purgeable_entry() {
    const MAX_THREADS: usize = 8; // model scale; kernel uses 256/256
    const MAX_TIMERS: usize = 8;

    for live_count in 0..MAX_THREADS {
        // `live_count` threads other than the arming one hold armed
        // deadlines; the queue is then filled to capacity with stale
        // events (mismatched deadlines / empty slots).
        let mut threads = BTreeMap::new();
        let mut events = Vec::new();
        for i in 0..live_count {
            threads.insert(
                i,
                TcbRow {
                    armed_deadline: 10_000 + i as u64,
                    dying: false,
                    assigned_cpu: 0,
                },
            );
            events.push((10_000 + i as u64, i));
        }
        let stale_needed = MAX_TIMERS - live_count;
        for j in 0..stale_needed {
            // stale: name a slot that either does not exist or whose
            // armed deadline differs from the event value.
            events.push((77_000 + j as u64, MAX_THREADS + j));
        }
        assert_eq!(events.len(), MAX_TIMERS);
        let kept = model_purge(&events, &threads, 0);
        assert_eq!(kept.len(), live_count);
        assert!(
            kept.len() < MAX_TIMERS,
            "live={live_count}: a full queue must free at least one slot"
        );
    }

    // Worst case: every other thread armed (255 live at kernel scale) —
    // still exactly one stale entry because the arming thread is the one
    // executing the purge with its own deadline not yet stored.
    let mut threads = BTreeMap::new();
    let mut events = Vec::new();
    for i in 0..(MAX_THREADS - 1) {
        threads.insert(
            i,
            TcbRow {
                armed_deadline: 50_000 + i as u64,
                dying: false,
                assigned_cpu: 0,
            },
        );
        events.push((50_000 + i as u64, i));
    }
    events.push((u64::MAX - 1, MAX_THREADS - 1)); // stale filler
    let kept = model_purge(&events, &threads, 0);
    assert_eq!(kept.len(), MAX_THREADS - 1);
}

// ── userspace decimal writer (production file, mounted above) ────────────

#[test]
fn u64_to_dec_writes_plain_decimal() {
    let mut buf = [0u8; 20];
    assert_eq!(dec::u64_to_dec(0, &mut buf), "0");
    assert_eq!(dec::u64_to_dec(7, &mut buf), "7");
    assert_eq!(dec::u64_to_dec(16_777_217, &mut buf), "16777217");
    assert_eq!(
        dec::u64_to_dec(u64::MAX, &mut buf),
        "18446744073709551615",
        "u64::MAX needs exactly 20 digits — the buffer size is pinned"
    );
}

// ── source pins ──────────────────────────────────────────────────────────

/// The userspace handler emits the post-mortem marker BEFORE the panic,
/// through SYS_PRINT (`syscalls::print`), with size and align fields —
/// the task panic handlers drop `PanicInfo`, so ordering here is the
/// only reason the OOM is identifiable on the serial log.
#[test]
fn alloc_error_handler_emits_mm_marker_before_panic() {
    let src = read_src("libveridian/src/allocator.rs");
    let handler_start = src
        .find("fn alloc_error_handler")
        .expect("libveridian allocator must carry the alloc_error_handler");
    let body = &src[handler_start..];
    let marker = body
        .find("\"[MM] heap alloc error size=\"")
        .expect("handler must print the [MM] heap alloc error marker");
    let align = body
        .find("\" align=\"")
        .expect("marker must carry the align field");
    let panic = body
        .find("panic!(")
        .expect("handler must still panic after the marker");
    assert!(marker < align, "size field printed before align field");
    assert!(
        align < panic,
        "the marker must be emitted BEFORE the panic — panic handlers ignore PanicInfo"
    );
    assert!(
        body.contains("crate::syscalls::print"),
        "marker goes through SYS_PRINT (serial), not an alloc-using formatter"
    );
}

/// Kernel-side: the kernel deliberately links no `alloc` crate — pin the
/// no-heap posture so a future `extern crate alloc` is a reviewed
/// decision, not a silent reintroduction.
#[test]
fn kernel_links_no_alloc_crate() {
    let main = read_src("kernel/src/main.rs");
    let live_alloc = main
        .lines()
        .map(str::trim)
        .any(|l| l == "extern crate alloc;");
    assert!(
        !live_alloc,
        "kernel must not link `alloc` — fixed-capacity collections only"
    );
    // The commented-out line documents the deliberate choice; keep it.
    assert!(main.contains("// extern crate alloc;"));
}

/// `arm_ipc_timeout` is typed (`-> bool`), purges stale entries on a full
/// queue, and stamps `ipc_timed_out` on the waiter before refusing — the
/// mark that lets the dispatch arm reuse `remove_timed_out_thread_from_ipc_queues`.
#[test]
fn arm_ipc_timeout_is_typed_and_purge_backed() {
    let src = read_src("kernel/src/sched/scheduler.rs");
    assert!(
        src.contains("pub fn arm_ipc_timeout(timeout_us: u64) -> bool"),
        "arm_ipc_timeout must return typed refusal, not ()"
    );
    assert!(
        src.contains("fn purge_stale_timer_events"),
        "stale-purge retry path must exist"
    );
    assert!(
        src.contains("purge_stale_timer_events(&mut q, cpu)"),
        "push failure must purge stale events before retrying"
    );
    assert!(
        src.contains("entry.tcb.ipc_timed_out = true"),
        "refusal must mark the waiter timed-out so its queue link goes stale"
    );
    assert!(
        src.contains("timer queue exhausted"),
        "refusal must print the [MM] marker for post-mortem"
    );
    let pred = read_src("kernel/src/sched/placement.rs");
    assert!(
        pred.contains("pub const fn timer_event_is_live_for_purge"),
        "purge liveness predicate must live in placement.rs (host-mountable)"
    );
}

/// Every bounded-wait arm site must consume the refusal — a bare
/// `arm_ipc_timeout_from_frame(frame);` call is the silent-wedge bug.
#[test]
fn all_bounded_wait_arms_handle_refusal() {
    let src = read_src("kernel/src/syscall/mod.rs");
    let bare = src.matches("arm_ipc_timeout_from_frame(frame);").count();
    assert_eq!(bare, 0, "bare arm call silently ignores refusal");
    let checked = src.matches("if !arm_ipc_timeout_from_frame(frame)").count();
    assert_eq!(
        checked, 10,
        "all 10 bounded-wait arm sites must refuse with SYS_ERR_TIMER_EXHAUSTED"
    );
    assert!(src.contains("return SYS_ERR_TIMER_EXHAUSTED;"));
    assert!(
        src.contains("remove_timed_out_thread_from_ipc_queues"),
        "refusal must unlink the just-committed wait (deadline-purge twin)"
    );
    // The refusal must also CONSUME the ipc_timed_out mark it set to make
    // the committed link stale — otherwise a later UNBOUNDED wait (r15=0,
    // which skips the arm entirely) wakes and misreads the leftover flag
    // as a real deadline fire.
    let arm_end = src
        .find("[MM] bounded wait refused: timer queue exhausted")
        .expect("refusal must print the [MM] bounded-wait marker");
    let refusal_region = &src[..arm_end];
    let take = refusal_region
        .rfind("scheduler::take_ipc_timeout();")
        .expect("refusal must consume the ipc_timed_out mark via take_ipc_timeout");
    let unlink = refusal_region
        .rfind("remove_timed_out_thread_from_ipc_queues")
        .expect("refusal must run the unlink sweep");
    assert!(
        unlink < take,
        "unlink sweep must run while the flag still makes the link stale, then take_ipc_timeout consumes it"
    );
    assert!(
        src.contains("-> bool"),
        "arm_ipc_timeout_from_frame must return the refusal"
    );
}

/// The new typed error keeps its ABI slot in BOTH twins — the name-set /
/// value-equality gate in abi_gates.rs then enforces equality.
#[test]
fn timer_exhausted_abi_slot_is_pinned_in_both_twins() {
    for path in [
        "shared/src/syscall_abi.rs",
        "kernel/src/syscall/abi.rs",
    ] {
        let src = read_src(path);
        assert!(
            src.contains("pub const SYS_ERR_TIMER_EXHAUSTED: u64 = u64::MAX - 11;"),
            "{path} must declare SYS_ERR_TIMER_EXHAUSTED at the -11 slot"
        );
    }
    // libveridian's bounded-wait wrapper documents the new refusal code.
    let wraps = read_src("libveridian/src/syscalls.rs");
    assert!(wraps.contains("SYS_ERR_TIMER_EXHAUSTED"));
}

/// The woken-drain `push` overflow is pinned unreachable by bound
/// equality (loop count == vec capacity); keep the invariant comment.
#[test]
fn woken_push_bound_is_pinned() {
    let src = read_src("kernel/src/ipc/endpoint.rs");
    assert!(
        src.contains("woken: &mut heapless::Vec<PoppedPeer, MAX_THREADS>"),
        "woken capacity stays MAX_THREADS — the loop bound"
    );
}

/// Probe wiring: kernel feature + module + call site after sched::init;
/// userspace feature on llm_agent + kernel passthrough + disk-builder
/// forward.
#[test]
fn probes_are_feature_gated_and_wired() {
    let ktoml = read_src("kernel/Cargo.toml");
    assert!(ktoml.contains("lane09-timer-queue-probe = []"));
    assert!(ktoml.contains("lane09-heap-oom-probe = []"));

    let smod = read_src("kernel/src/sched/mod.rs");
    assert!(smod.contains("feature = \"lane09-timer-queue-probe\""));
    let main = read_src("kernel/src/main.rs");
    assert!(main.contains("sched::timer_queue_probe::run()"));
    let probe = read_src("kernel/src/sched/timer_queue_probe.rs");
    for marker in [
        "[LANE09] timer-queue: begin",
        "stale-fill",
        "re-arm-after-purge",
        "verdict=PASS",
        "verdict=FAIL",
    ] {
        assert!(probe.contains(marker), "probe missing marker: {marker}");
    }

    let ltoml = read_src("llm_agent/Cargo.toml");
    assert!(ltoml.contains("lane09-heap-oom-probe = []"));
    let lmain = read_src("llm_agent/src/main.rs");
    assert!(lmain.contains("try_reserve_exact"));
    assert!(lmain.contains("[LANE09] heap-oom: begin"));
    let ps = read_src("tools/create-disk.ps1");
    assert!(
        ps.contains("lane09-heap-oom-probe"),
        "create-disk must forward the task-side probe feature"
    );
}
