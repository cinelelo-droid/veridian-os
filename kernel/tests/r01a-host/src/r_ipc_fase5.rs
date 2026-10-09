//! r_ipc_fase5 — lane `ipc-fase5` (IPC Fase 5): TIMEOUT WITH HONEST
//! SEMANTICS. R15 is redefined clean — from a *relative* µs budget the
//! contract mislabelled "deadline" to an **absolute instant** on the
//! published scheduler clock `TelemetryData.sched_now_us` (the BSP
//! `local_ticks` face, RO on the n page at `0x7FFF_FF00_0048` --
//! corr-ipc-fase5 re-aim: sched_now_us is byte 72).
//! `0` = block forever (unchanged sentinel); a deadline already reached
//! at arm time (`deadline <= sched_now_us`) is the new `IPC_TIMEOUT_LAPSED`
//! leg — `SYS_ERR_IPC_TIMEOUT` on the same syscall, the caller never
//! parked, no TimerEvent queued — the queue-full refusal's exact shape.
//! A `SYS_CALL`'s single R15 binds the whole call: the reply wait
//! re-arms the SAME instant. The idle BSP re-arms a 1 ms
//! `IDLE_CLOCK_HEARTBEAT_US` so the published clock can never freeze
//! while a blocked timer is outstanding. NBSEND/NBRECV never consult
//! R15; `SYS_WAIT` refuses `r15 != 0` outright. ADR
//! `docs/adr/IPC-FASE5.md`.
//!
//! What this lane pins:
//!   * FUNCTIONAL (real `sched/timer_rearm.rs` mounted verbatim):
//!     `deadline_remaining(d, now)` partitions the clock face —
//!     `Some(d - now)` iff `d > now`, `None` at-and-past the instant
//!     (the LAPSED class boundary `deadline == now` lands lapsed);
//!     `IDLE_CLOCK_HEARTBEAT_US` is the nonzero 1 ms heartbeat;
//!   * scheduler anchors: the `deadline_us` arm signature, the
//!     lapsed-refuse leg before `wait_seq` is stamped, the
//!     `q.local_ticks.saturating_add(remaining_us)` conversion, the
//!     `ipc_deadline`/`ipc_wait_seq` stamps, `IPC_TIMEOUT_LAPSED` /
//!     `IPC_TIMEOUT_ARMED` markers, the `publish_sched_now_us`
//!     adjoined to the BSP `local_ticks` mutation, and the idle-BSP
//!     heartbeat arm inside `schedule_next_timer`;
//!   * syscall anchors: `arm_ipc_timeout_from_frame`'s `frame.r15 == 0`
//!     forever short-circuit + the `!arm…` guard before every park,
//!     the NB doors never consulting `frame.r15`, and `SYS_WAIT`'s
//!     loud `r15 != 0` refusal;
//!   * clock plumbing anchors: `telemetry.rs` `sched_now_us` static +
//!     publish + reader, `TelemetryData.sched_now_us` field, the
//!     libveridian `sched_now_us`/`ipc_deadline_after` helpers at
//!     `0x7FFF_FF00_0048`, and the sweep pin: every surviving
//!     `inout("r15")` carries a derived instant or `0u64` — no raw
//!     budget survives;
//!   * contract anchors: the R15 register cell's absolute-instant
//!     redefinition, the `MAX-1` error row's at-arm lapsed wording,
//!     §3.6 item 2's redefinition, the NB rows' `R15 unused`, the
//!     Fase-5 dispositions section, the §13 `ipc-fase5` row and the
//!     manifest marker + TelemetryData field list;
//!   * model anchors: `Wait.deadline`, `Model.now` + `Action::Tick`,
//!     `deadline_domain`, `Thread.call_deadline` (the reply wait
//!     re-arms the caller's instant), `Event::{Tick, BindLapsed}`,
//!     `TimerFire`'s `deadline <= now` gate + `at` field, invariants
//!     I10/I11, the `directed_retry_loop_skew_absolute_bounds_span`
//!     interleaving, the loom twin's `World.now`/`Wait.deadline` +
//!     `loom_timeout_fires_only_at_or_after_deadline`, and the kani
//!     twin's symbolic-deadline gate;
//!   * bookkeeping: ADR `docs/adr/IPC-FASE5.md`, contract
//!     "Recorded dispositions (IPC Fase 5)", lane doc
//!     `docs/tracku/IPC_FASE5.md`, sidecar
//!     `kernel/logs/solo-integration/ipc-fase5.cmd.txt`, the TRACK-U
//!     `| ipc-fase5-* |` END row, this decl at lib.rs END, and the
//!     sorted `successor_admits` MODS/ROWS inserts.
//!
//! Sibling pins asserting the REVOKED relative-budget shape
//! (`timeout_us` parameter name, `R15 … relative … budget` wording)
//! go expected-red by design — re-aimed in-lane where the pin's own
//! anchor moved (r28_3's signature flat_between, r28_2's pinned
//! vfs `call_deadline` arm), classified in the sidecar otherwise.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::timer_rearm::{deadline_remaining, IDLE_CLOCK_HEARTBEAT_US};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/ipc-fase5.cmd.txt";
    const ADR: &str = "docs/adr/IPC-FASE5.md";
    const LANEDOC: &str = "docs/tracku/IPC_FASE5.md";
    const CONTRACT: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
    const FREEZE: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const TIMER_REARM: &str = "kernel/src/sched/timer_rearm.rs";
    const TELEMETRY: &str = "kernel/src/syscall/telemetry.rs";
    const SYSCALL_MOD: &str = "kernel/src/syscall/mod.rs";
    const SHARED_ABI: &str = "shared/src/syscall_abi.rs";
    const LIBVERIDIAN: &str = "libveridian/src/syscalls.rs";
    const VFS_MAIN: &str = "vfs_server/src/main.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MODEL: &str = "kernel/tests/ipc-model/src/model.rs";
    const EXPLORE: &str = "kernel/tests/ipc-model/src/explore.rs";
    const LOOM_MODEL: &str = "kernel/tests/ipc-model/src/loom_model.rs";
    const KANI_PROOFS: &str = "kernel/tests/ipc-model/src/kani_proofs.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Slice the FLATTENED source from `start_marker` to `end_marker`.
    /// Panics when either is absent — a moved anchor is a pin failure,
    /// never a silent pass.
    fn flat_between(src: &str, start_marker: &str, end_marker: &str) -> String {
        let f = flat(src);
        let start = f
            .find(start_marker)
            .unwrap_or_else(|| panic!("{start_marker} not found"));
        let rest = &f[start..];
        let end = rest
            .find(end_marker)
            .unwrap_or_else(|| panic!("{end_marker} not found after {start_marker}"));
        rest[..end].to_string()
    }

    /// Assert every token appears in `body` in order.
    fn assert_in_order(body: &str, order: &[&str]) {
        let mut pos = 0usize;
        for token in order {
            let found = body[pos..]
                .find(token)
                .unwrap_or_else(|| panic!("{token} missing after offset {pos}"));
            pos += found + token.len();
        }
    }

    /// The whole dispatch match arm from `arm_sig` to the next
    /// same-indent `SYS_` arm — the per-door honest slice.
    fn match_arm<'a>(src: &'a str, arm_sig: &str) -> &'a str {
        let start = src
            .find(arm_sig)
            .unwrap_or_else(|| panic!("missing `{arm_sig}`"));
        let rest = &src[start..];
        let end = rest[arm_sig.len()..]
            .find("\n        SYS_")
            .map(|i| arm_sig.len() + i)
            .unwrap_or(rest.len());
        &rest[..end]
    }

    // ---------------------------------------------------------------
    // FUNCTIONAL — `timer_rearm.rs` mounted verbatim (lib.rs #[path]).
    // ---------------------------------------------------------------

    /// The arm-time conversion's partition: `deadline_remaining` is
    /// `Some(d - now)` strictly after `now`, `None` at-and-past it —
    /// the boundary `deadline == now` is lapsed (`<=` semantics, the
    /// "reached expires immediately" contract row), never a 0-tick arm.
    #[test]
    fn deadline_remaining_partitions_the_clock_face() {
        for now in [0u64, 1, 2, 1_000, u64::MAX - 1] {
            // strictly future → the honest remaining span.
            let d = now.saturating_add(1);
            assert_eq!(deadline_remaining(d, now), Some(1), "d={d} now={now}");
            // the boundary and the past → LAPSED (None).
            assert_eq!(deadline_remaining(now, now), None, "boundary d==now");
            let past = now.saturating_sub(1);
            if past < now {
                assert_eq!(deadline_remaining(past, now), None, "past d<now");
            }
        }
        // far-future still returns the full span — no hidden cap.
        assert_eq!(deadline_remaining(u64::MAX, 0), Some(u64::MAX));
        // the wire `0` never reaches this fn (the forever short-circuit)
        // — but as an instant, `0` is lapsed at every `now >= 0`.
        assert_eq!(deadline_remaining(0, 0), None);
    }

    /// The idle-BSP heartbeat keeps the published clock moving so a
    /// pending IPC deadline can never stall on a masked LAPIC: the
    /// const is the 1 ms value the ADR pins.
    #[test]
    fn idle_clock_heartbeat_is_the_pinned_constant() {
        assert_eq!(IDLE_CLOCK_HEARTBEAT_US, 1_000);
        assert_ne!(IDLE_CLOCK_HEARTBEAT_US, 0, "a 0 heartbeat masks the LAPIC");
    }

    // ---------------------------------------------------------------
    // Kernel anchors — scheduler.rs arm + LAPSED leg + clock publish.
    // ---------------------------------------------------------------

    /// The arm's new signature and its three legs in order: the
    /// arm-time LAPSED consult (before `wait_seq` is even stamped —
    /// nothing is queued), the `local_ticks + remaining` conversion,
    /// and the armed stamps/markers.
    #[test]
    fn anchors_arm_signature_and_lapsed_leg() {
        let arm = flat_between(
            &read_anchor(SCHED),
            "pubfnarm_ipc_timeout(deadline_us:u64,door:&'staticstr,ep:u64)",
            "pubfntake_ipc_timeout",
        );
        assert_in_order(
            &arm,
            &[
                // the absolute instant converts against the PUBLISHED
                // clock — not the caller's count, not per-core local
                // ticks verbatim.
                "timer_rearm::deadline_remaining(deadline_us,now_us)",
                // LAPSED leg: flag timed-out, log, refuse BEFORE the
                // wait_seq stamp — nothing is ever armed.
                "entry.tcb.ipc_timed_out=true;",
                "IPC_TIMEOUT_LAPSEDidx={}deadline={}now={}",
                "returnfalse;",
                "letdeadline=q.local_ticks.saturating_add(remaining_us);",
                "letwait_seq=q.next_wait_seq;",
                "push_timer_event(&mutq,TimerEvent{",
                "entry.tcb.ipc_deadline=deadline;",
                "entry.tcb.ipc_wait_seq=wait_seq;",
                "entry.tcb.ipc_timed_out=false;",
                "IPC_TIMEOUT_ARMEDidx={}deadline={}",
            ],
        );
        // the old parameter name is revoked — the field is an instant.
        assert!(
            !arm.contains("timeout_us:u64"),
            "arm_ipc_timeout still names its input timeout_us"
        );
    }

    /// The published clock: `publish_sched_now_us(q.local_ticks)` rides
    /// the single `local_ticks` mutation under `cpu == 0`, and the
    /// idle-BSP heartbeat keeps `now` advancing so a pending deadline
    /// can never freeze on a masked LAPIC.
    #[test]
    fn anchors_clock_publish_and_idle_heartbeat() {
        let sched = flat(&read_anchor(SCHED));
        assert!(
            sched.contains("crate::syscall::publish_sched_now_us(q.local_ticks)"),
            "the local_ticks mutation lost its publish"
        );
        assert_in_order(
            &sched,
            &[
                "q.local_ticks+=elapsed;",
                "publish_sched_now_us(q.local_ticks);",
            ],
        );
        let next = flat_between(
            &sched,
            "pubfnschedule_next_timer(q:&mutCoreQueue)",
            "///Drainexpiredtimerevents",
        );
        assert_in_order(
            &next,
            &[
                "letevt_delay=ifevt.deadline>q.local_ticks{evt.deadline-q.local_ticks}else{1};",
                "delay=evt_delay;",
                // IPC-FASE5 — delay==0 = fully idle BSP: mask only the
                // LAPIC after arming the heartbeat, never freeze `now`.
                "ifdelay==0&&crate::mm::tlb::current_cpu_index()==0{",
                "delay=timer_rearm::IDLE_CLOCK_HEARTBEAT_US;",
                "q.last_programmed_delay=delay;",
                "crate::arch::TimerImpl::set_oneshot(delay);",
            ],
        );
        let tr = flat(&read_anchor(TIMER_REARM));
        for anchor in [
            "pubconstIDLE_CLOCK_HEARTBEAT_US:u64=1_000;",
            "pubconstfndeadline_remaining(deadline_us:u64,now_us:u64)->Option<u64>{",
        ] {
            assert!(tr.contains(anchor), "timer_rearm.rs lost {anchor}");
        }
    }

    /// The n-page clock cell + reader: `sched_now_us` static,
    /// `publish_sched_now_us` single-writer, the `sched_now_us`
    /// reader, and the `TelemetryData` field at byte 72 (corr-ipc-fase5
    /// re-aim).
    #[test]
    fn anchors_telemetry_page_and_reader() {
        let tel = flat(&read_anchor(TELEMETRY));
        for anchor in ["sched_now_us", "publish_sched_now_us", "pubfnsched_now_us("] {
            assert!(tel.contains(anchor), "telemetry.rs lost {anchor}");
        }
        let abi = flat(&read_anchor(SHARED_ABI));
        assert!(
            abi.contains("sched_now_us"),
            "TelemetryData lost the sched_now_us field"
        );
        // the reader's byte offset is pinned by the field order —
        // libveridian reads 0x7FFF_FF00_0048 verbatim.
        // Re-aim (corr-ipc-fase5): sched_now_us is byte 72.
        let lib = flat(&read_anchor(LIBVERIDIAN));
        assert_in_order(
            &lib,
            &[
                "pubfnsched_now_us(",
                "0x7FFF_FF00_0048u64",
                "pubfnipc_deadline_after(",
            ],
        );
        assert!(
            lib.contains("read_volatile"),
            "sched_now_us must read volatile"
        );
    }

    /// Every blocking IPC park is deadline-gated: the `r15 == 0`
    /// forever short-circuit names the field's sentinel honestly, and
    /// every park is preceded by the `!arm…` guard that resolves a
    /// lapsed/Refused arm in-syscall.
    #[test]
    fn anchors_dispatch_arm_gate_and_wait_refusal() {
        let m = flat(&read_anchor(SYSCALL_MOD));
        assert!(
            m.contains("frame.r15==0||scheduler::arm_ipc_timeout(frame.r15,"),
            "arm_ipc_timeout_from_frame lost its r15==0 short-circuit"
        );
        // every park leg carries the same refusal-gated shape — the
        // guard consumes `ipc_timed_out` and returns the typed error.
        let guards = m.matches("if!arm_ipc_timeout_from_frame(frame,syscall_num){ipc_timed_out();returnSYS_ERR_IPC_TIMEOUT;}").count();
        assert!(
            guards >= 8,
            "expected >= 8 arm-gated park legs, found {guards}"
        );
        // SYS_WAIT has no deadline input — a nonzero r15 is a loud
        // refusal, never a silent forever-wait.
        let src = read_anchor(SYSCALL_MOD);
        let wait = match_arm(&src, "SYS_WAIT => {");
        assert!(
            wait.contains("frame.r15 != 0") && wait.contains("r15 deadline unsupported"),
            "SYS_WAIT lost its nonzero-r15 refusal"
        );
    }

    /// Program rule 4: NBSEND/NBRECV never consult R15 — the register
    // map comments say `unused` and no arm body reads `frame.r15`.
    #[test]
    fn anchors_nb_doors_never_consult_r15() {
        let src = read_anchor(SYSCALL_MOD);
        for door in ["SYS_NBSEND => {", "SYS_NBRECV => {"] {
            let arm = match_arm(&src, door);
            assert!(
                !arm.contains("frame.r15"),
                "{door} consults frame.r15 — the NB doors must never arm"
            );
            assert!(
                arm.contains("R15") && arm.contains("unused"),
                "{door} lost its R15-unused register-map comment"
            );
        }
    }

    /// The wire-side sweep: every surviving `inout("r15")` carries a
    /// DERIVED instant (`ipc_deadline_after`/`deadline_after`/
    /// `sched_now_us`) or the verbatim `0u64` forever — no raw budget
    /// const or arithmetic expression rides R15 anymore.
    #[test]
    fn anchors_userland_every_r15_is_derived_or_zero() {
        for path in [
            LIBVERIDIAN,
            VFS_MAIN,
            "userland_rt/src/lib.rs",
            "pm/src/spawn_door.rs",
            "init/src/pm_delegation.rs",
            "bootcheck/src/gauntlet.rs",
            "ipc_copyout/src/main.rs",
            "ipc_timeout/src/main.rs",
            "crates/virtio-blk-driver/src/main.rs",
        ] {
            let src = read_anchor(path);
            for line in src.lines() {
                let l = line.trim();
                if !l.contains("inout(\"r15\")") {
                    continue;
                }
                assert!(
                    l.contains("0u64")
                        || l.contains("ipc_deadline_after")
                        || l.contains("deadline_after")
                        || l.contains("sched_now_us"),
                    "{path}: raw-budget R15 survived — {l}"
                );
            }
        }
    }

    // ---------------------------------------------------------------
    // Contract + freeze anchors.
    // ---------------------------------------------------------------

    /// The R15 cell's clean redefinition — absolute instant on the
    /// published `sched_now_us` clock, `0` forever unchanged, lapsed
    /// resolves in-syscall — plus the per-door `R15=deadline` rows and
    /// the error table's at-arm wording.
    #[test]
    fn anchors_contract_r15_absolute_redefinition() {
        let c = flat(&read_anchor(CONTRACT));
        for anchor in [
            "an**absoluteinstant**onthepublishedschedulerclock`TelemetryData.sched_now_us`",
            "alreadyreachedexpires**immediately**as`SYS_ERR_IPC_TIMEOUT`withoutqueueing",
            "`deadline≤sched_now_us`",
            "a`SYS_CALL`'ssingleR15bindsthewholecall",
            "`SYS_WAIT`has**no**deadlineinput",
            // the NB doors' R15 cell stays unused — the row itself is
            // the zero-timeout.
            "leaveR15**unused**",
            "R15=deadline",
            "alreadyreachedatarmtime",
        ] {
            assert!(c.contains(anchor), "contract lost {anchor}");
        }
        // the dispositions section records the lane's rulings.
        let cc = read_anchor(CONTRACT);
        assert!(
            cc.contains("Recorded dispositions (IPC Fase 5 —"),
            "contract lost the Fase-5 dispositions section"
        );
    }

    /// The freeze ledger row + the derived manifest's marker and
    /// TelemetryData field list.
    #[test]
    fn anchors_freeze_row_and_manifest() {
        let f = read_anchor(FREEZE);
        assert!(
            f.contains("ipc-fase5"),
            "ABI-FREEZE-1.0 §13 lost the ipc-fase5 record row"
        );
        let m = read_anchor(MANIFEST);
        assert!(
            m.contains("ipc-fase5"),
            "manifest lost the ipc-fase5 amendment marker"
        );
        assert!(
            m.contains("sched_now_us"),
            "manifest TelemetryData field list lost sched_now_us"
        );
    }

    // ---------------------------------------------------------------
    // Model + twins anchors.
    // ---------------------------------------------------------------

    /// The model's absolute-deadline surface: `Model.now`/`Action::Tick`
    /// clock, the parametrized `deadline` input + domain, the lapsed
    /// bind leg, the shared-instant reply spawn, the `deadline <= now`
    /// fire gate, and the named retry-loop-skew interleaving.
    #[test]
    fn anchors_model_absolute_deadline_surface() {
        let m = flat(&read_anchor(MODEL));
        for anchor in [
            "pubdeadline:Option<u64>",
            "pubcall_deadline:Option<u64>",
            "pubnow:u64",
            "pubconstMAX_NOW:u64=6;",
            "Action::Tick",
            "fntick(",
            "deadline_domain(now:u64)",
            "Event::BindLapsed{",
            "w.deadline.is_some_and(|d|d<=self.now)",
            "fndirected_retry_loop_skew_absolute_bounds_span(",
            "fndirected_lapsed_at_bind_never_blocks(",
            "fndirected_timer_fires_only_at_or_after_deadline(",
            "fndirected_reply_wait_shares_caller_instant(",
            "fndirected_wait_door_refuses_deadline(",
        ] {
            assert!(m.contains(anchor), "ipc-model lost {anchor}");
        }
    }

    /// I10 (fires only at-or-after the instant) + I11 (a lapsed bind
    /// never parks) in the checker + the loom/kani twins' clock.
    #[test]
    fn anchors_invariants_and_twins() {
        let e = read_anchor(EXPLORE);
        for anchor in [
            "I10 timer-fired-early",
            "I11 lapsed-wait-armed",
            "I11 lapsed-owner-blocked",
            "S armed-without-instant",
        ] {
            assert!(e.contains(anchor), "explore.rs lost {anchor}");
        }
        let l = read_anchor(LOOM_MODEL);
        for anchor in [
            "pub deadline: AtomicU64",
            "pub now: AtomicU64",
            "loom_timeout_fires_only_at_or_after_deadline",
        ] {
            assert!(l.contains(anchor), "loom_model.rs lost {anchor}");
        }
        let k = read_anchor(KANI_PROOFS);
        assert!(
            k.contains("deadline.is_some_and(|d| d <= m.now)"),
            "kani gate lost the deadline term"
        );
    }

    // ---------------------------------------------------------------
    // Bookkeeping — ADR, lane doc, tracker row, sidecar, own decl.
    // ---------------------------------------------------------------

    /// ADR + lane doc + the lib.rs END decl + sorted admits + TRACK-U
    /// END row + sidecar presence — the lane's full record.
    #[test]
    fn bookkeeping_lane_record_complete() {
        let adr = read_anchor(ADR);
        for anchor in ["sched_now_us", "absolute", "IPC_TIMEOUT_LAPSED", "Decisão"] {
            assert!(adr.contains(anchor), "ADR lost {anchor}");
        }
        let doc = read_anchor(LANEDOC);
        assert!(doc.contains("IPC-FASE5") || doc.contains("Fase 5"));
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| ipc-fase5"),
            "TRACK-U lost the ipc-fase5 END row"
        );
        let _sidecar = read_anchor(SIDECAR);
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.trim_end().ends_with("pub mod r_ipc_fase5;")
                || lib.trim_end().ends_with("pub mod r_sweep_w16_census;") || lib.trim_end().ends_with("pub mod r_w25_ambient_inventory;") || lib.trim_end().ends_with("pub mod r_corr_w25_pidfd;") || lib.trim_end().ends_with("pub mod r_w25_heal_derived;") || lib.trim_end().ends_with("pub mod r_fix_w25_sys2_vspace;") /* Re-aim (w25-sys2-vspace): this lane's END decl */ || lib.trim_end().ends_with("pub mod r_fix_w25_ucv_aliasing;") /* Re-aim (fix-w25-ucv-aliasing): this lane's END decl */, /* Re-aim (sweep-w16-census): this lane's END decl admitted */
            "r_ipc_fase5 must be the LAST decl at lib.rs END"
        );
        assert!(crate::successor_admits("pub mod r_ipc_fase5;"));
        assert!(crate::successor_admits("| ipc-fase5-absolute-deadline |"));
    }
}
