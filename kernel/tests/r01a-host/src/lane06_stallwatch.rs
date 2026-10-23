//! Lane-06 round-3 — stall watchdog production diagnostic.
//!
//! Model side: `kernel/src/stallwatch.rs` is `#[path]`-mounted — the
//! same `WatchState` FSM, `mute_window`/`frame_decodable` predicates and
//! `LineFmt` byte-formatter the live driver (`l04_stall_dump.rs`) runs
//! inside the BSP timer tick. The tests pin:
//!
//!   * threshold policy — dump fires at exactly `QUIET_THRESHOLD_TICKS`
//!     of COM1 silence, only when armed, redumps on the
//!     `REDUMP_EVERY_TICKS` cadence, and caps at `MAX_DUMPS`;
//!   * wedge-safety — the driver file's try_lock-only discipline is
//!     source-pinned (no `.lock(`, no `serial_print`, `table busy`
//!     report on contention, bounded `MAX_DUMP_LINES`);
//!   * unconditional telemetry — the COM1 byte heartbeat, IRQ heartbeat
//!     and BSP-tick call site are pinned free of `l04-stall-dump` cfgs;
//!   * the arm surface — feature born-armed via `cfg!`, SYS_STALLWATCH
//!     dispatch arm, and the `stallwatch` shell verb wiring.

#[path = "../../../src/stallwatch.rs"]
mod stallwatch;

use stallwatch::{
    frame_decodable, mute_window, pack_status, LineFmt, TickOutcome, WatchState,
    MAX_DUMP_LINES, MAX_DUMPS, QUIET_THRESHOLD_TICKS, REDUMP_EVERY_TICKS, SAVED_FRAME_BYTES,
};

fn kernel_src(rel: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/../../src/{}",
        env!("CARGO_MANIFEST_DIR"),
        rel
    ))
    .unwrap_or_else(|e| panic!("read {rel}: {e}"))
}

fn tree_src(rel: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/../../../{}",
        env!("CARGO_MANIFEST_DIR"),
        rel
    ))
    .unwrap_or_else(|e| panic!("read {rel}: {e}"))
}

// ── WatchState FSM ────────────────────────────────────────────────────

#[test]
fn live_traffic_resets_quiet() {
    let mut st = WatchState::default();
    assert_eq!(st.tick(1, 1, true), TickOutcome::Live);
    assert_eq!(st.quiet, 0);
    // Boot silence (seq never moved off 0) is not a stall.
    for t in 2..(2 + QUIET_THRESHOLD_TICKS + 10) {
        assert_eq!(st.tick(t, 0, true), TickOutcome::Live);
    }
    assert_eq!(st.dumps, 0);
}

#[test]
fn dump_fires_at_exact_threshold_when_armed() {
    let mut st = WatchState::default();
    assert_eq!(st.tick(1, 5, true), TickOutcome::Live); // seq seen
    for k in 1..QUIET_THRESHOLD_TICKS {
        assert_eq!(
            st.tick(1 + k, 5, true),
            TickOutcome::Quiet,
            "tick {k}: dump must not fire before threshold"
        );
    }
    // The threshold-th quiet tick fires.
    assert_eq!(
        st.tick(1 + QUIET_THRESHOLD_TICKS, 5, true),
        TickOutcome::Dump
    );
    assert_eq!(st.dumps, 1);
}

#[test]
fn unarmed_never_dumps_but_bookkeeping_still_runs() {
    let mut st = WatchState::default();
    assert_eq!(st.tick(1, 5, false), TickOutcome::Live);
    for k in 1..QUIET_THRESHOLD_TICKS + 500 {
        assert_eq!(st.tick(1 + k, 5, false), TickOutcome::Quiet);
    }
    assert_eq!(st.dumps, 0);
    assert!(st.quiet >= QUIET_THRESHOLD_TICKS);
    // Arming mid-silence is honest about the span — the accumulated
    // quiet already exceeds the threshold, so the next armed tick dumps.
    assert_eq!(
        st.tick(1 + QUIET_THRESHOLD_TICKS + 500, 5, true),
        TickOutcome::Dump
    );
}

#[test]
fn redump_cadence_and_max_dumps() {
    let mut st = WatchState::default();
    assert_eq!(st.tick(1, 5, true), TickOutcome::Live);
    for k in 1..QUIET_THRESHOLD_TICKS {
        assert_eq!(st.tick(1 + k, 5, true), TickOutcome::Quiet);
    }
    let first = 1 + QUIET_THRESHOLD_TICKS;
    assert_eq!(st.tick(first, 5, true), TickOutcome::Dump);
    // No redump before REDUMP_EVERY ticks have passed.
    for k in 1..REDUMP_EVERY_TICKS {
        assert_eq!(st.tick(first + k, 5, true), TickOutcome::Quiet);
    }
    assert_eq!(st.tick(first + REDUMP_EVERY_TICKS, 5, true), TickOutcome::Dump);
    assert_eq!(st.dumps, 2);
    // Burn the remaining budget: MAX_DUMPS total, never more.
    let mut t = first + REDUMP_EVERY_TICKS;
    while st.dumps < MAX_DUMPS {
        t += REDUMP_EVERY_TICKS;
        assert_eq!(st.tick(t, 5, true), TickOutcome::Dump);
    }
    assert_eq!(st.dumps, MAX_DUMPS);
    for k in 1..(3 * REDUMP_EVERY_TICKS) {
        assert_eq!(st.tick(t + k, 5, true), TickOutcome::Quiet);
    }
    // Traffic resumes → liveness wins over the armed threshold.
    assert_eq!(st.tick(t + 3 * REDUMP_EVERY_TICKS, 6, true), TickOutcome::Live);
    assert_eq!(st.quiet, 0);
}

#[test]
fn quiet_span_survives_disarm_rearm() {
    let mut st = WatchState::default();
    assert_eq!(st.tick(1, 5, true), TickOutcome::Live);
    for k in 1..100 {
        assert_eq!(st.tick(1 + k, 5, false), TickOutcome::Quiet);
    }
    assert_eq!(st.quiet, 99);
}

// ── Mute window ───────────────────────────────────────────────────────

#[test]
fn mute_window_edges() {
    assert!(!mute_window(10, 0, 50), "unscheduled (start=0) is never muted");
    assert!(!mute_window(10, 20, 20), "empty window is never muted");
    assert!(!mute_window(19, 20, 50), "before start");
    assert!(mute_window(20, 20, 50), "at start");
    assert!(mute_window(49, 20, 50), "last in-window tick");
    assert!(!mute_window(50, 20, 50), "end is exclusive");
    // Wrap-safe: a window crossing the u64 boundary still closes.
    let start = u64::MAX - 10;
    assert!(mute_window(u64::MAX - 5, start, start.wrapping_add(100)));
    assert!(mute_window(0, start, start.wrapping_add(100)));
    assert!(mute_window(88, start, start.wrapping_add(100)), "wrap: last in-window tick");
    assert!(!mute_window(89, start, start.wrapping_add(100)), "wrap: end is exclusive");
    assert!(!mute_window(u64::MAX - 11, start, start.wrapping_add(100)));
}

// ── frame_decodable ───────────────────────────────────────────────────

#[test]
fn frame_decode_bounds() {
    const STACK: u64 = 256 * 1024;
    let ktop = 0xFFFF_8000_1010_0000u64;
    let kbase = ktop - STACK;
    assert!(!frame_decodable(0, ktop, STACK), "null frame");
    assert!(!frame_decodable(ktop - 0x80, 0, STACK), "never-started thread (ktop=0)");
    assert!(!frame_decodable(kbase - 1, ktop, STACK), "below usable window = guard band");
    assert!(frame_decodable(kbase, ktop, STACK), "first usable byte");
    assert!(
        frame_decodable(ktop - SAVED_FRAME_BYTES, ktop, STACK),
        "frame exactly filling the top"
    );
    assert!(
        !frame_decodable(ktop - SAVED_FRAME_BYTES + 1, ktop, STACK),
        "frame crossing ktop"
    );
    assert!(!frame_decodable(ktop - 1, ktop, STACK), "partial frame at top");
    // Audit fix: a wrapped sf+0x80 must not bypass the ktop bound.
    assert!(!frame_decodable(u64::MAX - 0x40, 0, STACK));
    assert!(!frame_decodable(u64::MAX - 0x40, u64::MAX, STACK));
    assert!(!frame_decodable(u64::MAX, u64::MAX, STACK));
    // A stale frame pointer naming another slot's window is still a
    // bounded, mapped read — range check passes (evidence stays honest).
    let other_top = ktop + STACK + 4096;
    assert!(frame_decodable(other_top - 0x80, other_top, STACK));
}

#[test]
fn saved_frame_bytes_matches_syscall_frame() {
    // The dump decodes 16 u64 regs = 0x80 bytes; the constant must
    // equal the kernel SyscallFrame size. Pin the kernel struct shape
    // by source (16 `pub <reg>: u64` fields in SyscallFrame).
    assert_eq!(SAVED_FRAME_BYTES, 0x80);
    let abi = kernel_src("syscall/abi.rs");
    let i = abi.find("pub struct SyscallFrame").expect("SyscallFrame");
    let body = &abi[i..i + 800];
    let n = body.matches(": u64,").count();
    assert!(n >= 16, "SyscallFrame shrank below 16 u64 fields ({n})");
}

// ── LineFmt ───────────────────────────────────────────────────────────

fn fmt(cap: usize, f: impl FnOnce(&mut LineFmt)) -> (String, bool) {
    let mut buf = vec![0u8; cap];
    let mut w = LineFmt::new(&mut buf);
    f(&mut w);
    (
        String::from_utf8(w.as_bytes().to_vec()).unwrap(),
        w.truncated(),
    )
}

#[test]
fn linefmt_dec_hex_opt_name() {
    let (s, t) = fmt(64, |w| w.dec(0));
    assert_eq!(s, "0");
    assert!(!t);
    let (s, _) = fmt(64, |w| w.dec(1234567890));
    assert_eq!(s, "1234567890");
    let (s, _) = fmt(64, |w| w.dec(u64::MAX));
    assert_eq!(s, "18446744073709551615");
    let (s, _) = fmt(64, |w| w.hex(0x1234abcd));
    assert_eq!(s, "0x000000001234abcd");
    let (s, _) = fmt(64, |w| w.hex(u64::MAX));
    assert_eq!(s, "0xffffffffffffffff");
    let (s, _) = fmt(64, |w| {
        w.opt_usize(Some(7));
        w.put(b'/');
        w.opt_usize(None);
        w.put(b'/');
        w.opt_u8(Some(2));
        w.put(b'/');
        w.opt_u8(None);
    });
    assert_eq!(s, "7/-/2/-");
    // Names: 12-char cap + non-printable sanitising.
    let mut name = [b'.'; 32];
    name[..8].copy_from_slice(b"consolex");
    let (s, _) = fmt(64, |w| w.name(&name, 8));
    assert_eq!(s, "consolex");
    let (s, _) = fmt(64, |w| w.name(&name, 99));
    assert_eq!(s, "consolex....", "len>12 clamps at 12");
    name[0] = 0x07;
    name[1] = 0xFF;
    let (s, _) = fmt(64, |w| w.name(&name, 2));
    assert_eq!(s, "..", "non-printable -> '.'");
    // A garbage len can never run past the 32-byte field.
    let (s, _) = fmt(64, |w| w.name(&name, usize::MAX));
    assert_eq!(s.len(), 12);
}

#[test]
fn linefmt_capacity_clamps_and_marks() {
    let (s, t) = fmt(8, |w| w.dec(1234567890));
    assert_eq!(s, "12345678");
    assert!(t, "overflow must mark truncated");
    let (s, t) = fmt(4, |w| w.hex(1));
    assert_eq!(s, "0x00");
    assert!(t);
}

// ── pack_status ───────────────────────────────────────────────────────

#[test]
fn status_packing_round_trip() {
    let st = pack_status(true, false, 3, 4097);
    assert_eq!(st & 1, 1);
    assert_eq!((st >> 1) & 1, 0);
    assert_eq!((st >> 8) & 0xFF_FFFF, 3);
    assert_eq!((st >> 32) & 0xFF_FFFF, 4097);
    let st = pack_status(false, true, 0, 0);
    assert_eq!(st, 0b10);
    // Saturation: huge counters clamp rather than aliasing fields.
    let st = pack_status(true, true, u64::MAX, u64::MAX);
    assert_eq!((st >> 8) & 0xFF_FFFF, 0xFF_FFFF);
    assert_eq!((st >> 32) & 0xFF_FFFF, 0xFF_FFFF);
}

// ── Source pins: wedge-safety + unconditional telemetry ───────────────

#[test]
fn driver_is_try_lock_only_and_bounded() {
    let src = kernel_src("l04_stall_dump.rs");
    // THE wedge-safety pin: a blocking acquire in the IRQ-context dump
    // would deadlock the tick against the very wedge it diagnoses.
    assert!(
        !src.contains(".lock("),
        "l04_stall_dump.rs must never take a blocking lock (try_lock only)"
    );
    assert!(src.contains("try_lock"), "dump must use try_lock");
    // The SERIAL mutex is sampled, never acquired.
    assert!(
        !src.contains("serial_print") && !src.contains("SERIAL.lock"),
        "dump must bypass the SERIAL mutex entirely"
    );
    // Contended tables report, never spin.
    assert!(src.contains("table busy"), "lock failure must print 'table busy'");
    assert!(src.contains("[WATCHDOG]"), "production [WATCHDOG] prefix");
    assert!(!src.contains("L04-SD"), "probe-era prefix must be gone");
    // Bounded output: the MAX_DUMP_LINES bound is wired into the loop.
    assert!(
        src.contains("MAX_DUMP_LINES"),
        "dump output must be line-bounded"
    );
    // The single-emission CAS keeps an IRQ dump and an operator dump
    // from interleaving mid-line.
    assert!(src.contains("DUMP_ACTIVE"), "single-emission latch required");
}

#[test]
fn heartbeat_and_tick_are_unconditional() {
    // serial.rs: the seq bump is emitted whether or not the dump is
    // armed — no l04 cfg gate may stand between write_byte and the seq.
    let serial = kernel_src("serial.rs");
    assert!(
        serial.contains("crate::stallwatch::UART_BYTE_SEQ"),
        "write_byte must bump stallwatch::UART_BYTE_SEQ"
    );
    assert!(
        !serial.contains("cfg(feature = \"l04-stall-dump\")"),
        "serial byte heartbeat must be unconditional"
    );
    assert!(
        serial.contains("com1_muted"),
        "COM1 mute check must gate write_byte"
    );
    // timer.rs: on_tick runs every BSP tick, ungated.
    let timer = kernel_src("arch/x86_64/timer.rs");
    assert!(timer.contains("crate::l04_stall_dump::on_tick();"));
    assert!(
        !timer.contains("cfg(feature = \"l04-stall-dump\")"),
        "the BSP-tick watchdog call must be unconditional"
    );
    // idt.rs: the IRQ heartbeat likewise.
    let idt = kernel_src("arch/x86_64/idt.rs");
    assert!(idt.contains("stallwatch::IRQ_ENTRY_SEQ"));
    assert!(!idt.contains("cfg(feature = \"l04-stall-dump\")"));
    // main.rs: both modules compile unconditionally — no l04 cfg
    // gate may survive anywhere in the file.
    let main = kernel_src("main.rs");
    assert!(main.contains("mod stallwatch;"));
    assert!(main.contains("mod l04_stall_dump;"));
    assert!(
        !main.contains("cfg(feature = \"l04-stall-dump\")"),
        "watchdog modules must compile unconditionally"
    );
}

#[test]
fn arm_surface_is_wired() {
    // Feature exists and stays default-OFF (pre-arm only when asked).
    let toml = tree_src("kernel/Cargo.toml");
    assert!(toml.contains("l04-stall-dump = []"), "feature flag must exist");
    let feat = toml.find("[features]").expect("[features]");
    let def = toml[feat..].find("default = []").expect("default = []");
    assert!(def < 200, "default feature set must remain empty");
    // Born-armed only under the feature: the static's initial value is
    // the cfg! literal.
    let sw = kernel_src("stallwatch.rs");
    assert!(sw.contains("AtomicBool::new(cfg!(feature = \"l04-stall-dump\"))"));
    // SYS_STALLWATCH = 73 in both ABI twins (the dense-numbering gate
    // pins them equal; here we pin the value + ops).
    for (label, abi) in [
        ("kernel", kernel_src("syscall/abi.rs")),
        ("shared", tree_src("shared/src/syscall_abi.rs")),
    ] {
        assert!(abi.contains("pub const SYS_STALLWATCH: u64 = 73;"), "{label}");
        for op in [
            "STALLWATCH_OP_STATUS: u64 = 0",
            "STALLWATCH_OP_ARM: u64 = 1",
            "STALLWATCH_OP_DISARM: u64 = 2",
            "STALLWATCH_OP_MUTE: u64 = 3",
            "STALLWATCH_OP_DUMP: u64 = 4",
        ] {
            assert!(abi.contains(op), "{label} missing {op}");
        }
    }
    // Dispatch arm exists.
    let dispatch = kernel_src("syscall/mod.rs");
    assert!(dispatch.contains("crate::syscall::abi::SYS_STALLWATCH =>"));
    // Shell verb exists.
    let init = tree_src("init/src/main.rs");
    assert!(init.contains("fn shell_stallwatch("));
    assert!(init.contains("SYS_STALLWATCH"));
}

#[test]
fn bound_constants_are_production_sized() {
    // The line bound must leave room for the 4 queue rows + footer in a
    // dump that scans all 256 slots — and stay small enough that a
    // polled 115200 UART (~86 µs/byte, ~120 B/line) finishes in a sane
    // wedge window (~1-2 s), not minutes.
    assert!(MAX_DUMP_LINES >= 8 && MAX_DUMP_LINES <= 96);
    // Raised 10 -> 40 for the lane-06 scripted gate: ~60 s of normal
    // early-boot COM1 silence consumed the entire original budget
    // before any real wedge could record thread state. 40 still caps
    // a stuck session (~200 s of redump coverage) but survives the
    // boot-quiet window.
    assert_eq!(MAX_DUMPS, 40);
    assert_eq!(QUIET_THRESHOLD_TICKS, 1500);
    assert_eq!(REDUMP_EVERY_TICKS, 500);
}

#[test]
fn bsp_tick_floor_while_armed() {
    // The quiet budget above is denominated in BSP timer-ISR landings,
    // but the scheduler is tickless: an idle BSP arms NO one-shot
    // (schedule_next_timer delay==0 disables the LAPIC timer), so a
    // real COM1 wedge on a quiet machine never reaches 1500 ticks —
    // live -smp 4 gate evidence: 95 s of silence serviced only 316 BSP
    // INT=0x20 landings. While the watchdog is armed, the BSP's own
    // arm must be capped at the ~10 ms cadence the watchdog was
    // calibrated for; APs and disarmed builds keep the demand arm.
    let sched = kernel_src("sched/scheduler.rs");
    assert!(
        sched.contains("WATCHDOG_TICK_CAP_MICROS"),
        "schedule_next_timer must carry the armed-BSP cadence floor"
    );
    assert!(
        sched.contains("current_cpu_index() == 0 && crate::stallwatch::armed()"),
        "the cap must apply only to the BSP arm and only while armed"
    );
    assert!(
        sched.contains("const WATCHDOG_TICK_CAP_MICROS: u64 = 10_000"),
        "cap must hold the ~100 Hz cadence the quiet budget assumes"
    );
    // The cap must run BEFORE the arm is recorded/programmed, i.e.
    // inside schedule_next_timer ahead of `last_programmed_delay` —
    // otherwise local_ticks would advance by the uncapped value while
    // the hardware fired early.
    let cap_at = sched.find("WATCHDOG_TICK_CAP_MICROS").unwrap();
    let arm_at = sched.find("q.last_programmed_delay = delay;").unwrap();
    assert!(cap_at < arm_at, "cap must precede the recorded arm");
}

#[test]
fn payload_span_is_linker_anchored() {
    // Regression pin for the -smp 4 scripted-shell wedge: the payload
    // span anchors used to be in-section `*_PAYLOAD_START/END` marker
    // statics whose `.x.text.end` input section was swallowed by the
    // preceding `*(.x.text .x.text.*)` glob, so the marker floated to
    // codegen-unit link order — mid-section for .shell.text once
    // shellkeys emitted after the marker's unit
    // (SHELL_PAYLOAD_END=0x52cf45 vs __shell_end=0x52d3a8). The payload
    // copy silently dropped the tail page and the shell #PF'd
    // (not-present i-fetch at 0x52d001) on the FIRST injected
    // keystroke — the 'console starvation' was a parked-faulted shell.
    // Span bounds must come from the linker-script section edges.
    let main = tree_src("init/src/main.rs");
    for sym in [
        "__echo_srv_start",
        "__echo_srv_end",
        "__registry_srv_start",
        "__registry_srv_end",
        "__shmem_srv_start",
        "__shmem_srv_end",
        "__console_srv_start",
        "__console_srv_end",
        "__shell_start",
        "__shell_end",
    ] {
        assert!(
            main.contains(&format!("static {sym}: u8;")),
            "init extern block must declare {sym}"
        );
    }
    for helper in ["shell_payload_start_addr", "shell_payload_end_inclusive_addr"] {
        assert!(main.contains(&format!("fn {helper}()")), "missing {helper}");
    }
    assert!(
        main.contains("addr_of!(__shell_start)"),
        "shell span must start at __shell_start"
    );
    assert!(
        main.contains("addr_of!(__shell_end)"),
        "shell span must end at __shell_end"
    );
    // The drifted marker statics must stay gone — a re-introduced
    // `.x.text.start`/`.x.text.end` static is invisible until the link
    // order shifts again. (Bare names stay legal in comments; the
    // regression vector is a `static` declaration or a `.x.text.end`
    // section attribute.)
    for marker in [
        "ECHO_SRV_PAYLOAD_START",
        "ECHO_SRV_PAYLOAD_END",
        "SHMEM_SRV_PAYLOAD_START",
        "SHMEM_SRV_PAYLOAD_END",
        "CONSOLE_SRV_PAYLOAD_START",
        "CONSOLE_SRV_PAYLOAD_END",
        "SHELL_PAYLOAD_START",
        "SHELL_PAYLOAD_END",
    ] {
        assert!(
            !main.contains(&format!("static {marker}")),
            "{marker} re-appeared — span anchors must stay linker-defined"
        );
    }
    for sec in [
        ".echo_srv.text.start",
        ".echo_srv.text.end",
        ".registry_srv.text.start",
        ".registry_srv.text.end",
        ".shmem_srv.text.start",
        ".shmem_srv.text.end",
        ".console_srv.text.start",
        ".console_srv.text.end",
        ".shell.text.start",
        ".shell.text.end",
    ] {
        assert!(
            !main.contains(&format!("link_section = \"{sec}\"")),
            "section-edge marker {sec} re-appeared"
        );
    }
    let reg = tree_src("init/src/registry_srv.rs");
    assert!(!reg.contains("static REGISTRY_SRV_PAYLOAD_START"));
    assert!(!reg.contains("static REGISTRY_SRV_PAYLOAD_END"));
    assert!(!reg.contains("link_section = \".registry_srv.text.start\""));
    assert!(!reg.contains("link_section = \".registry_srv.text.end\""));
    assert!(reg.contains("addr_of!(__registry_srv_start)"));
    assert!(reg.contains("addr_of!(__registry_srv_end)"));
    // The anchors are defined in init/linker.ld at the edges of each
    // dedicated text subsection — `start` before the first input,
    // `end` after the last, so codegen-unit order cannot move them.
    let ld = tree_src("init/linker.ld");
    for name in ["echo_srv", "registry_srv", "shmem_srv", "console_srv", "shell"] {
        let s = format!("__{name}_start = .;");
        let e = format!("__{name}_end = .;");
        assert!(ld.contains(&s), "linker.ld must emit {s}");
        assert!(ld.contains(&e), "linker.ld must emit {e}");
    }
}

#[test]
fn serial_input_drain_is_bounded() {
    // The serial input driver is a pri-140 yield-poll loop — the only
    // non-yielding path inside it is the LSR data-ready drain. A stuck
    // or phantom RX-ready bit (or an RX flood) would pin that band on
    // its CPU forever without ever signaling the console — the -smp 4
    // stallwatch gate reproduced exactly this shape (pri-140 input
    // thread, dispatch count frozen at 1, COM1 silent while IRQ entries
    // kept racing). The inner drain must be iteration-bounded so the
    // loop always reaches the signal + yield.
    let init = tree_src("init/src/main.rs");
    let entry = init
        .find("fn serial_input_thread_entry")
        .expect("serial input driver must exist");
    let body = &init[entry..entry + 8000];
    assert!(
        body.contains("drained <"),
        "LSR drain loop must carry an iteration bound"
    );
    // The driver is the only never-blocking pri-140 band on its core:
    // even with the drain bounded, a yield-only pass is re-elected at
    // every schedule point under strict priority, so every lower band
    // co-located on the queue starves (stallwatch-r4: run-children on
    // q1 at dc=0 behind cur=17). The pass must end in a bounded BLOCK —
    // the nap notification + deadline — with yield only as the
    // refused-wait fallback.
    assert!(
        body.contains("wait_timeout(CPTR_SERIAL_NAP_NOTIF"),
        "input driver must block on the nap notification between drains"
    );
    let nap = body.find("wait_timeout(CPTR_SERIAL_NAP_NOTIF").unwrap();
    let tail = &body[nap..];
    assert!(
        tail.contains("yield_now()"),
        "refused-wait fallback must keep the yield pass"
    );
}

#[test]
fn run_component_pin_is_stealable_ap_set() {
    // stallwatch-r4 gate evidence: `run` children were hard-pinned to
    // cpu1 (mask 0x2). cpu1 happens to host the serial-input driver —
    // the only never-blocking pri-140 band — so under strict-priority
    // arbitration every pri-128 child sat Ready-but-undispatched
    // (watchdog dumps: q1 `cur=17 ready=7`, every spawned `tcb-child`
    // `dc=0`), spawn_exit never exited, its row never freed, and the
    // battery wedged on `spawn table full` a step early. Worse, the
    // single-bit mask made the chain unstealable, so cpu2/cpu3 burned
    // ~11k futile pull-task IPIs. The pin must cover the whole AP set
    // (every online CPU except the BSP) so work stealing can drain the
    // child off a hot queue; the BSP bit must stay clear.
    let loader = tree_src("init/src/loader.rs");
    let pin = loader
        .find("set_affinity(tcb_slot,")
        .expect("run-component affinity pin must remain");
    let call = &loader[pin..pin + 200];
    let arg_start = call.find(',').unwrap() + 1;
    let arg_end = call[arg_start..].find(')').unwrap() + arg_start;
    let mask_arg = call[arg_start..arg_end].trim();
    assert!(
        mask_arg != "0x2" && mask_arg != "0x1",
        "single-CPU pin ({mask_arg}) reintroduces the q1 starvation wedge"
    );
    let mask = u64::from_str_radix(mask_arg.trim_start_matches("0x"), 16)
        .or_else(|_| mask_arg.parse::<u64>())
        .expect("pin mask must be a literal so the BSP bit is auditable");
    assert_eq!(
        mask & 0x1,
        0,
        "BSP bit must stay clear — the pin exists to keep `run` off cpu0"
    );
    assert!(
        mask.count_ones() > 1,
        "mask must span multiple APs so steal scans can admit the child"
    );
}
