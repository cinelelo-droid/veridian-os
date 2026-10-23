//! Lane-09 r10 `top` — host coverage for the scheduler-visibility work:
//!
//!   1. **The shared telemetry ABI.** `shared/src/syscall_abi.rs` is
//!      `#[path]`-mounted verbatim: the `sched_rows` block's offsets,
//!      row layout, sentinel discipline, and the one-page bound are the
//!      same layout the kernel publisher and the ring-3 `top` reader
//!      compile.
//!   2. **The STARVED predicate.** The shell renders `STARVED` for a
//!      queue-resident row (`ready_since != 0`) whose queued age
//!      exceeds `SCHED_STARVE_TICKS`. The predicate is modelled here
//!      against the same constant and driven over its truth table.
//!   3. **The wait-accumulator arithmetic.** The unlink-time charge
//!      (`wait += now - ready_since`, then `ready_since = 0`) is pure
//!      integer math — driven directly over the boundary cases.
//!   4. **Source pins** for what cannot run on host: the TCB counter
//!      fields, the queue-funnel stamps, the dispatch increments
//!      (slowpath + both IPC fastpaths), the tid-last publish order,
//!      the `top`/`sched` verb, `SPAWN_OP_PRIO`, and the `hello park`
//!      evidence mode.

#[path = "../../../../shared/src/syscall_abi.rs"]
mod shared_abi;

use shared_abi::{
    SchedTelemetryRow, TelemetryData, SCHED_STARVE_TICKS, SCHED_TELEMETRY_NAME,
    SCHED_TELEMETRY_ROWS,
};

fn kernel_src(rel: &str) -> String {
    std::fs::read_to_string(format!("{}/../../src/{}", env!("CARGO_MANIFEST_DIR"), rel))
        .unwrap_or_else(|e| panic!("read {rel}: {e}"))
        .replace("\r\n", "\n")
}

fn init_src(rel: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/../../../init/src/{}",
        env!("CARGO_MANIFEST_DIR"),
        rel
    ))
    .unwrap_or_else(|e| panic!("read {rel}: {e}"))
    .replace("\r\n", "\n")
}

fn tool_src(rel: &str) -> String {
    std::fs::read_to_string(format!("{}/../../../{}", env!("CARGO_MANIFEST_DIR"), rel))
        .unwrap_or_else(|e| panic!("read {rel}: {e}"))
        .replace("\r\n", "\n")
}

// ── 1. ABI: the sched_rows block ───────────────────────────────────

/// The mirror must be appended at the struct tail, bounded by the one
/// page the loader maps — pin the exact arithmetic the `top` renderer
/// and the kernel publisher both rely on.
#[test]
fn sched_rows_is_tail_and_page_bounded() {
    let rows_off = core::mem::offset_of!(TelemetryData, sched_rows);
    let row_sz = core::mem::size_of::<SchedTelemetryRow>();
    // 7 u64 counters + the 32-byte name field, packed C-order.
    assert_eq!(row_sz, 7 * 8 + SCHED_TELEMETRY_NAME, "row is seven u64s + name");
    assert_eq!(
        rows_off + SCHED_TELEMETRY_ROWS * row_sz,
        core::mem::size_of::<TelemetryData>(),
        "sched_rows must be the tail field"
    );
    assert!(
        core::mem::size_of::<TelemetryData>() <= 4096,
        "TelemetryData ({} B) must fit its one 4 KiB page",
        core::mem::size_of::<TelemetryData>()
    );
    // Sanity: the bound leaves headroom but mirrors a real fraction of
    // MAX_THREADS — 44 rows at 88 B each (3872 B block).
    assert_eq!(SCHED_TELEMETRY_ROWS * row_sz, 3872);
}

/// `tid` is the occupancy sentinel AND the release point: it must be
/// the FIRST field of the row so the tid-last publish / tid-first
/// clear discipline reads consistently to a lock-free consumer.
#[test]
fn row_layout_places_tid_first() {
    assert_eq!(core::mem::offset_of!(SchedTelemetryRow, tid), 0);
    assert_eq!(
        core::mem::offset_of!(SchedTelemetryRow, state),
        8,
        "state follows tid"
    );
    assert_eq!(
        core::mem::offset_of!(SchedTelemetryRow, name),
        7 * 8,
        "name trails the seven counters"
    );
    assert_eq!(SCHED_TELEMETRY_NAME, 32, "name mirrors Tcb::name [u8;32]");
}

/// The starvation window stays in the sane band the lane-06 RCA
/// motivates: far above a legitimate round-robin wait, well inside a
/// human-detectable stall at ~100 Hz (~10 ms/tick).
#[test]
fn starve_window_is_bounded_and_sane() {
    assert!(SCHED_STARVE_TICKS >= 100, "window too tight — noise flags");
    assert!(
        SCHED_STARVE_TICKS <= 60_000,
        "window too loose — undetectable (~10 min)"
    );
}

// ── 2. The STARVED predicate ───────────────────────────────────────

/// Mirror of the shell's render predicate: a row is STARVED iff it is
/// still queue-resident (ready_since != 0) and its queued age —
/// `uptime_ticks - ready_since`, saturating — exceeds the window.
fn starved(now: u64, ready_since: u64) -> bool {
    ready_since != 0 && now.saturating_sub(ready_since) > SCHED_STARVE_TICKS
}

#[test]
fn starved_predicate_truth_table() {
    let window = SCHED_STARVE_TICKS;
    // Not queue-resident: never starved, whatever the clock says.
    assert!(!starved(0, 0));
    assert!(!starved(u64::MAX, 0));
    // Freshly queued: under the window.
    assert!(!starved(100, 100));
    assert!(!starved(100 + window, 100), "age == window is not yet starved");
    // Boundary: age > window.
    assert!(starved(100 + window + 1, 100), "age window+1 flags");
    assert!(starved(1_000_000, 1));
    // Clock anomaly (row reads ahead of now — torn snapshot): saturate
    // to 0, never a negative-age false flag.
    assert!(!starved(50, 100));
    // Exactly `window` ticks of residency: still not flagged (strict >).
    assert!(!starved(10 + window, 10));
    assert!(starved(10 + window + 1, 10));
}

// ── 3. The wait-accumulator arithmetic ─────────────────────────────

/// Model of `remove_from_ready_queues_inner`'s charge: on unlink,
/// `wait += now - ready_since` then `ready_since = 0`. Queue stints
/// accumulate; a re-placement restarts the stint.
struct WaitAcct {
    wait: u64,
    since: u64,
}

impl WaitAcct {
    fn unlink(&mut self, now: u64) {
        if self.since != 0 {
            self.wait = self.wait.saturating_add(now.saturating_sub(self.since));
            self.since = 0;
        }
    }
}

#[test]
fn wait_accumulation_charges_full_stints() {
    let mut acct = WaitAcct { wait: 0, since: 0 };
    // Stint 1: enqueue at 10, dispatch at 40 -> charge 30.
    acct.since = 10;
    acct.unlink(40);
    assert_eq!(acct.wait, 30);
    assert_eq!(acct.since, 0);
    // Stint 2: enqueue at 100, suspend-unlink at 125 -> +25.
    acct.since = 100;
    acct.unlink(125);
    assert_eq!(acct.wait, 55);
    // Unlink with no residency (blocked-path remove): charges nothing.
    acct.unlink(1_000);
    assert_eq!(acct.wait, 55);
    // Clock anomaly inside a stint: saturates to a zero charge.
    acct.since = 500;
    acct.unlink(400);
    assert_eq!(acct.wait, 55);
    assert_eq!(acct.since, 0);
}

// ── 4. Source pins — kernel counters, funnels, mirror, reader ──────

#[test]
fn tcb_carries_the_four_counters_zeroed() {
    let src = kernel_src("sched/tcb.rs");
    for field in [
        "pub sched_dispatches: u64,",
        "pub sched_last_run_tick: u64,",
        "pub sched_ready_since: u64,",
        "pub sched_wait_ticks: u64,",
    ] {
        assert!(src.contains(field), "Tcb missing {field}");
    }
    for init in [
        "sched_dispatches: 0,",
        "sched_last_run_tick: 0,",
        "sched_ready_since: 0,",
        "sched_wait_ticks: 0,",
    ] {
        assert!(src.contains(init), "Tcb::new missing {init}");
    }
}

#[test]
fn queue_funnels_stamp_and_charge() {
    let src = kernel_src("sched/scheduler.rs");
    // Both push_ready_back_inner arms stamp the residency clock.
    assert_eq!(
        src.matches("entry.tcb.sched_ready_since = crate::arch::x86_64::timer::ticks();")
            .count(),
        2,
        "push_ready_back_inner must stamp ready_since in both arms"
    );
    // The unlink charges wait_ticks and clears residency.
    assert!(src.contains("entry.tcb.sched_wait_ticks = entry"));
    assert!(src.contains("sched_wait_ticks\n                .saturating_add("));
    // Dispatch stamps dispatches+last_run in do_switch_inner.
    assert!(src.contains("entry.tcb.sched_dispatches =\n                    entry.tcb.sched_dispatches.saturating_add(1);"));
    assert!(src.contains(
        "entry.tcb.sched_last_run_tick = crate::arch::x86_64::timer::ticks();"
    ));
    // Slot recycle + free hide the row.
    assert_eq!(src.matches("crate::syscall::clear_sched_row(").count(), 3,
        "alloc_slot recycle, alloc_storm free, and delete_thread must all clear");
}

#[test]
fn ipc_fastpaths_count_dispatches_and_parks() {
    let src = kernel_src("arch/x86_64/syscall.rs");
    // Both fastpath dispatches increment + stamp (lookup + reply).
    assert_eq!(
        src.matches("sched_dispatches =\n").count(),
        2,
        "both fastpaths must increment sched_dispatches"
    );
    assert_eq!(
        src.matches("sched_last_run_tick =").count(),
        2,
        "both fastpaths must stamp sched_last_run_tick"
    );
    // Both fastpath parks republish state.
    assert_eq!(
        src.matches("crate::syscall::publish_sched_row(").count(),
        4,
        "2 park mirrors + 2 dispatch mirrors on the fastpath"
    );
}

#[test]
fn publish_is_tid_last_clear_is_tid_first() {
    let src = kernel_src("syscall/telemetry.rs");
    let publish = src.split("pub fn publish_sched_row").nth(1).unwrap();
    let publish = publish.split("pub fn clear_sched_row").next().unwrap();
    let tid_pos = publish.rfind("row.tid.store").unwrap();
    let name_pos = publish.rfind("write_volatile").unwrap();
    assert!(
        tid_pos > name_pos,
        "publish_sched_row must store tid AFTER every other field"
    );
    let clear = src.split("pub fn clear_sched_row").nth(1).unwrap();
    let first_store = clear.find("row.tid.store(0").unwrap();
    let second_store = clear.find("row.state.store(0").unwrap();
    assert!(
        first_store < second_store,
        "clear_sched_row must store tid=0 FIRST"
    );
    // Init zero-fills the whole block.
    assert!(src.contains("sched_rows: [const {"));
}

#[test]
fn reader_renders_rows_and_starved_flag() {
    let src = init_src("main.rs");
    // The verb exists with its sched alias and reads the shared page.
    assert!(src.contains("fn shell_top_command(shell_shmem: *mut SharedBuffer)"));
    assert!(src.contains("&raw const *b\"top\" as *const u8, 3"));
    assert!(src.contains("&raw const *b\"sched\" as *const u8, 5"));
    assert!(src.contains("SCHED_TELEMETRY_ROWS"));
    assert!(src.contains("SCHED_STARVE_TICKS"));
    // The flag renders next to the starved row.
    assert!(src.contains("*b\"  STARVED\""));
    // Row fields read straight off the page.
    for field in [
        "tid",
        "state",
        "dispatches",
        "last_run_tick",
        "ready_since",
        "wait_ticks",
        "priority",
    ] {
        assert!(
            src.contains(&format!("sched_rows[i].{field}")),
            "top renderer missing sched_rows[i].{field}"
        );
    }
    // The starvation knob + service op are wired.
    // Integration (c3073c126) renumbered PRIO 17 -> 22: 17 is
    // SPAWN_OP_VFS_RENAME in the merged spawn-op table (16..=21 are
    // taken), and the shell client (`shell_prio_command`) sends 22.
    assert!(src.contains("const SPAWN_OP_PRIO: u64 = 22;"));
    assert!(src.contains("SPAWN_OP_PRIO => spawn_op_prio(out)"));
    assert!(src.contains("fn shell_prio_command"));
    assert!(src.contains("fn spawn_op_prio(out: &RecvOutput) -> u64"));
    assert!(src.contains("tcb_set_priority(tcb_slot, prio)"));
}

/// Regression pin for the live-evidence bug the first run exposed:
/// `sweep_spawn_rows` proves liveness by re-setting the child's
/// priority every ~250ms. While it hardcoded 128, any `prio`-lowered
/// row was silently re-boosted (a real kernel-side remove+requeue
/// that also restamped `ready_since` — explaining `queued=0t` and
/// dispatches that never froze). The probe must re-assert the row's
/// STORED priority, which `mark_live` resets to the spawn default and
/// `spawn_op_prio` commits on success; the kernel's
/// `priority == new_priority` early-out then makes the probe a true
/// no-op on a healthy row.
#[test]
fn dead_probe_reasserts_stored_priority() {
    let main = init_src("main.rs");
    let probe = main.split("fn spawn_row_alive").nth(1).unwrap();
    let probe = probe.split('}').next().unwrap();
    assert!(
        probe.contains("(*rows).priority(row as usize)"),
        "spawn_row_alive must read the row's stored priority"
    );
    assert!(
        !probe.contains("251 + row * 10, 128"),
        "spawn_row_alive must not hardcode the 128 re-set — it un-`prio`s a lowered row"
    );
    // The committed knob must land on the row ledger.
    let op = main.split("fn spawn_op_prio").nth(1).unwrap();
    assert!(op.contains("note_priority(idx as usize, prio as u8)"));
    // The ledger field + accessors exist and reset on row reuse.
    let rows = init_src("dynrows.rs");
    assert!(rows.contains("pub priority: u8"));
    assert!(rows.contains("pub fn note_priority(&mut self, row: usize, prio: u8)"));
    assert!(rows.contains("pub fn priority(&self, row: usize) -> u8"));
    let live = rows.split("pub fn mark_live").nth(1).unwrap();
    assert!(live.contains("r.priority = 128;"));
}

#[test]
fn hello_park_mode_is_staged() {
    let src = tool_src("hello/src/main.rs");
    assert!(src.contains("argv == &b\"park\"[..]"));
    assert!(src.contains("park mode: yield-looping (starvation target)"));
    // And the initramfs must still stage the ELF (unchanged contract).
    let disk = tool_src("tools/create-disk.ps1");
    assert!(disk.contains("hello.elf"), "hello.elf must stay staged");
}
