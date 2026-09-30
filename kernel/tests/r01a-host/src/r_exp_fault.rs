//! r_exp_fault — lane `exp-fault` (A-EXP-FAULT-1): typed fault delivery
//! to userland, seL4-style fault notifications (ADR `docs/adr/EXP-FAULT.md`).
//!
//! `SYS_TCB_SET_FAULT_NOTIFICATION` (row 91) binds a victim TCB's ring-3
//! faults to a Notification + badge; the CALLER is the handler. A routed
//! fault parks the victim `Faulted` and queues a deferred delivery on the
//! leaf `PENDING_FAULT_DELIVERIES` queue; the drain (thread context)
//! signals the badge once the park is published. The typed record
//! (vector/CR2/RIP/error code) rides the existing `FaultSnapshot` via
//! row 28; the reply is row 27.
//!
//! Pin legs:
//! - census — row 91 on both twins, dense numbering `0..=91`, the
//!   `SYS_ERR_FAULT_*` band `MAX-26..=28` disjoint from every other
//!   `SYS_ERR_*` word (IRQ `MAX-21..=24`, IPC), the re-pointed lapse
//!   floor, the two KILLED-class exit reasons, the manifest census.
//! - executable semantics (`crate::fault_route`, the production file
//!   mounted verbatim) — `classify_fault` (L1/L2/D5/legacy), the
//!   `handler_live` predicate, `classify_drain` (Signal/Defer/Drop/Kill,
//!   generation + seq + inflight gates), `validate_bind` (badge rule,
//!   L3 self + 2-cycle), the leaf queue (flag, coalesce per victim slot,
//!   newest-wins, overflow counted).
//! - source anchors — the exception hook ahead of the row-26 lookup, the
//!   `cs & 3` gate (L4), the dispatch arm's refusal order, the scheduler
//!   mechanism (drain, `fault_kill_parked`, `park_current_killed`, the
//!   `fault_inflight` clears on reply/suspend), the abi.rs drain hook,
//!   the const assert bounding the queue by `MAX_THREADS`.
//! - bookkeeping — ADR, amendment, contract §3.9, freeze §13 row,
//!   sidecar, TRACK-U row, lib.rs admits + END decl.
//!
//! Parked legs (no host seam — the harness `sched` is a shim without
//! `ThreadState::Faulted`, `CORE_QUEUES` or `block_current`, and mounts
//! neither `interrupts.rs` nor `syscall/mod.rs`): the end-to-end
//! exception → park → drain → signal → reply run, the
//! `fault_kill_parked` hold, and `park_current_killed`'s switch. They
//! are source-pinned here and recorded "parked" verbatim in the sidecar.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::fault_route::{
        classify_drain, classify_fault, handler_live, pending_fault_deliveries_dropped,
        pending_fault_delivery_count, queue_pending_fault_delivery,
        take_pending_fault_deliveries, validate_bind, DrainVerdict, FaultBindError,
        FaultRoute, FaultVerdict, PeerState, PeerView, PendingFaultDelivery, VictimView,
        PENDING_FAULT_DELIVERIES_MAX,
    };
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SHARED_ABI: &str = "shared/src/syscall_abi.rs";
    const KERNEL_ABI: &str = "kernel/src/syscall/abi.rs";
    const MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const ROUTE: &str = "kernel/src/sched/fault_route.rs";
    const INTERRUPTS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const LIBV: &str = "libveridian/src/syscalls.rs";
    const ADR: &str = "docs/adr/EXP-FAULT.md";
    const AMENDMENT: &str = "docs/ring0/decisions/A-EXP-FAULT-1-FAULT-NOTIFICATION.md";
    const CONTRACT: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
    const FREEZE: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const SIDECAR: &str = "kernel/logs/solo-integration/exp-fault.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// `pub const SYS_<X>: u64 = <decimal>;` rows (numbers only).
    fn sys_rows(src: &str) -> Vec<(String, u64)> {
        src.lines()
            .filter_map(|l| {
                let l = l.trim();
                let rest = l.strip_prefix("pub const SYS_")?;
                let (name, tail) = rest.split_once(": u64 = ")?;
                // A trailing `// ...` comment (the kernel twin's
                // `SYS_PRINT` carries one) is not part of the value.
                let tail = tail.split("//").next()?.trim_end();
                let num = tail.strip_suffix(';')?;
                let v: u64 = num.parse().ok()?;
                Some((format!("SYS_{name}"), v))
            })
            .collect()
    }

    /// `pub const SYS_ERR_<X>: u64 = u64::MAX - <n>;` (and `= u64::MAX;`).
    fn err_words(src: &str) -> Vec<(String, u64)> {
        src.lines()
            .filter_map(|l| {
                let l = l.trim();
                let rest = l.strip_prefix("pub const SYS_ERR_")?;
                let (name, tail) = rest.split_once(": u64 = ")?;
                let tail = tail.strip_suffix(';')?;
                let n = if tail == "u64::MAX" {
                    0
                } else {
                    tail.strip_prefix("u64::MAX - ")?.parse().ok()?
                };
                Some((format!("SYS_ERR_{name}"), n))
            })
            .collect()
    }

    fn live(generation: u64, state: PeerState) -> PeerView {
        PeerView {
            present: true,
            generation,
            dying: false,
            state,
        }
    }

    fn route(handler_idx: usize, handler_gen: u64, badge: u64) -> FaultRoute {
        FaultRoute {
            notification: Capability::new(CapType::Notification, CapRights::WRITE, 0x77),
            badge,
            handler_idx,
            handler_gen,
        }
    }

    fn entry(victim_idx: usize, victim_gen: u64, seq: u64, badge: u64) -> PendingFaultDelivery {
        PendingFaultDelivery {
            victim_idx,
            victim_gen,
            seq,
            route: route(1, 5, badge),
        }
    }

    fn flush_queue() {
        let _ = take_pending_fault_deliveries();
        // A push that raced a take leaves the flag clear with entries
        // queued; one push+take cycle re-publishes and empties.
        if pending_fault_delivery_count() != 0 {
            let _ = queue_pending_fault_delivery(entry(0, 0, 0, 1));
            let _ = take_pending_fault_deliveries();
        }
        assert_eq!(pending_fault_delivery_count(), 0);
    }

    // ------------------------------------------------------------------
    // CENSUS — numbering, twins, band, floor, exit reasons.
    // ------------------------------------------------------------------

    #[test]
    fn census_row_91_on_both_twins_and_values() {
        assert_eq!(veridian_shared::syscall_abi::SYS_TCB_SET_FAULT_NOTIFICATION, 91);
        assert_eq!(crate::syscall::abi::SYS_TCB_SET_FAULT_NOTIFICATION, 91);
        for path in [SHARED_ABI, KERNEL_ABI] {
            let src = read_anchor(path);
            assert!(
                src.contains("pub const SYS_TCB_SET_FAULT_NOTIFICATION: u64 = 91;"),
                "{path}: row 91 missing"
            );
            assert!(src.contains("pub const SYS_NBRECV: u64 = 90;"), "{path}: row 90 moved");
            assert!(src.contains("pub const SYS_NBSEND: u64 = 89;"), "{path}: row 89 moved");
            assert!(src.contains("pub const SYS_IRQ_CONTROL: u64 = 88;"), "{path}: row 88 moved");
            assert!(
                src.contains("pub const SYS_TCB_SET_IPC_BUFFER: u64 = 87;"),
                "{path}: row 87 moved"
            );
        }
    }

    /// Dense numbering: the served-number set is exactly `0..=91` on both
    /// twins, and the twins carry the same `SYS_*` rows.
    #[test]
    fn census_numbering_is_contiguous_and_twins_match() {
        let shared = sys_rows(&read_anchor(SHARED_ABI));
        let kernel = sys_rows(&read_anchor(KERNEL_ABI));
        let mut s: Vec<_> = shared.iter().filter(|(n, _)| !n.starts_with("SYS_ERR_")).cloned().collect();
        let mut k: Vec<_> = kernel.iter().filter(|(n, _)| !n.starts_with("SYS_ERR_")).cloned().collect();
        s.sort();
        k.sort();
        assert_eq!(s, k, "the twins' SYS_* row surfaces must be identical");
        let mut values: Vec<u64> = s.iter().map(|(_, v)| *v).collect();
        values.sort_unstable();
        values.dedup();
        assert_eq!(values, (0..=91).collect::<Vec<u64>>(), "rows must be dense 0..=91");
        assert_eq!(s.len(), 101, "101 `pub const SYS_*` names over 92 rows");
    }

    /// The fault band is `MAX-26..=28`, every `SYS_ERR_*` word is unique
    /// (no collision with `SYS_ERR_IRQ_*` `MAX-21..=24` nor
    /// `SYS_ERR_IPC_*`), and both twins declare the same words.
    #[test]
    fn census_fault_band_is_free_and_disjoint() {
        use veridian_shared::syscall_abi as s;
        assert_eq!(s::SYS_ERR_FAULT_DENIED, u64::MAX - 26);
        assert_eq!(s::SYS_ERR_FAULT_BADGE, u64::MAX - 27);
        assert_eq!(s::SYS_ERR_FAULT_LOOP, u64::MAX - 28);
        assert_eq!(crate::syscall::abi::SYS_ERR_FAULT_DENIED, s::SYS_ERR_FAULT_DENIED);
        assert_eq!(crate::syscall::abi::SYS_ERR_FAULT_BADGE, s::SYS_ERR_FAULT_BADGE);
        assert_eq!(crate::syscall::abi::SYS_ERR_FAULT_LOOP, s::SYS_ERR_FAULT_LOOP);
        let mut shared = err_words(&read_anchor(SHARED_ABI));
        let mut kernel = err_words(&read_anchor(KERNEL_ABI));
        shared.sort();
        kernel.sort();
        assert_eq!(shared, kernel, "SYS_ERR_* alphabet must match on both twins");
        let mut ns: Vec<u64> = shared.iter().map(|(_, n)| *n).collect();
        let total = ns.len();
        ns.sort_unstable();
        ns.dedup();
        assert_eq!(ns.len(), total, "a SYS_ERR_* word is declared twice: {shared:?}");
        for (name, n) in &shared {
            if name.starts_with("SYS_ERR_IRQ_") {
                assert!((21..=24).contains(n), "{name} left the IRQ band");
            }
            if name.starts_with("SYS_ERR_FAULT_") {
                assert!((26..=28).contains(n), "{name} left the FAULT band");
            }
        }
        assert_eq!(s::SYS_ERR_IPC_WOULD_BLOCK, u64::MAX - 25, "IPC word unmoved");
    }

    #[test]
    fn census_lapse_floor_follows_the_band() {
        use veridian_shared::syscall_abi as s;
        assert_eq!(s::LAPSE_BAND_FLOOR, s::SYS_ERR_FAULT_LOOP);
        for w in [s::SYS_ERR_FAULT_DENIED, s::SYS_ERR_FAULT_BADGE, s::SYS_ERR_FAULT_LOOP] {
            assert!(s::is_lapse_word(w), "{w:#x} must classify as a lapse word");
        }
        assert!(s::is_lapse_word(s::SYS_ERR_IPC_WOULD_BLOCK));
        assert!(!s::is_lapse_word(u64::MAX - 29), "MAX-29 is the first free data word");
        assert!(read_anchor(SHARED_ABI).contains("pub const LAPSE_BAND_FLOOR: u64 = SYS_ERR_FAULT_LOOP;"));
    }

    #[test]
    fn census_exit_reasons_killed_class() {
        use veridian_shared::syscall_abi as s;
        assert_eq!(s::EXIT_REASON_FAULT_LOOP, 3);
        assert_eq!(s::EXIT_REASON_FAULT_UNDELIVERABLE, 4);
        assert_eq!(crate::syscall::abi::EXIT_REASON_FAULT_LOOP, 3);
        assert_eq!(crate::syscall::abi::EXIT_REASON_FAULT_UNDELIVERABLE, 4);
        let reasons = [
            s::EXIT_REASON_TCB_DELETE,
            s::EXIT_REASON_KERNEL_TEARDOWN,
            s::EXIT_REASON_FAULT_REPLY_PARK,
            s::EXIT_REASON_FAULT_LOOP,
            s::EXIT_REASON_FAULT_UNDELIVERABLE,
        ];
        assert_eq!(reasons, [0, 1, 2, 3, 4], "KILLED reasons dense and distinct");
    }

    #[test]
    fn census_manifest_arm_and_member_counts() {
        let m = read_anchor(MANIFEST);
        assert!(m.contains("SYS_TCB_SET_FAULT_NOTIFICATION: u64 = 91"));
        assert!(m.contains("arm SYS_TCB_SET_FAULT_NOTIFICATION"));
        assert!(m.contains("arms = 90"), "dispatch arm census — re-aim intentionally");
        assert!(m.contains("members = 92"), "dispatch member census — re-aim intentionally");
        assert!(m.contains("LAPSE_BAND_FLOOR: u64 = SYS_ERR_FAULT_LOOP"));
        assert!(m.contains("A-EXP-FAULT-1-FAULT-NOTIFICATION.md sha256:"));
    }

    // ------------------------------------------------------------------
    // EXECUTABLE — the production policy file, mounted verbatim.
    // ------------------------------------------------------------------

    #[test]
    fn handler_live_requires_exact_incarnation_and_runnable_state() {
        assert!(handler_live(live(7, PeerState::Running), 7));
        assert!(handler_live(live(7, PeerState::Other), 7));
        assert!(handler_live(live(7, PeerState::Suspended), 7));
        assert!(!handler_live(live(7, PeerState::Running), 8), "generation-exact");
        assert!(!handler_live(live(7, PeerState::Terminal), 7));
        assert!(!handler_live(live(7, PeerState::Faulted), 7), "a faulted handler cannot serve");
        assert!(!handler_live(PeerView::ABSENT, 0));
        let dying = PeerView { dying: true, ..live(7, PeerState::Running) };
        assert!(!handler_live(dying, 7));
    }

    /// L1/L2 kill before any route is consulted; D5 kills on a dead
    /// handler; a live handler delivers; no route is legacy.
    #[test]
    fn classify_fault_loop_rules_and_dead_handler() {
        let ok = Some((live(5, PeerState::Other), 5));
        assert_eq!(classify_fault(false, false, ok), FaultVerdict::Deliver);
        assert_eq!(classify_fault(false, false, None), FaultVerdict::Legacy);
        // L1: refault while the previous delivery is in flight.
        assert_eq!(classify_fault(true, false, ok), FaultVerdict::KillLoop);
        assert_eq!(classify_fault(true, false, None), FaultVerdict::KillLoop);
        // L2: the faulting thread is a designated handler.
        assert_eq!(classify_fault(false, true, ok), FaultVerdict::KillLoop);
        assert_eq!(classify_fault(false, true, None), FaultVerdict::KillLoop);
        // D5: recycled / dying / terminal / faulted / absent handler.
        for view in [
            live(6, PeerState::Other),
            PeerView { dying: true, ..live(5, PeerState::Other) },
            live(5, PeerState::Terminal),
            live(5, PeerState::Faulted),
            PeerView::ABSENT,
        ] {
            assert_eq!(
                classify_fault(false, false, Some((view, 5))),
                FaultVerdict::KillUndeliverable,
                "{view:?}"
            );
        }
    }

    #[test]
    fn classify_drain_signals_only_the_parked_exact_fault() {
        let h = live(5, PeerState::Other);
        let parked = VictimView {
            peer: live(9, PeerState::Faulted),
            fault_seq: 3,
            fault_inflight: true,
        };
        assert_eq!(classify_drain(9, 3, parked, h, 5), DrainVerdict::Signal);
        // D3: never signal before the park — the victim is still Running.
        let running = VictimView { peer: live(9, PeerState::Running), ..parked };
        assert_eq!(classify_drain(9, 3, running, h, 5), DrainVerdict::Defer);
        // L5 / generations: stale entries drop without effect.
        assert_eq!(classify_drain(8, 3, parked, h, 5), DrainVerdict::Drop, "recycled slot");
        assert_eq!(classify_drain(9, 2, parked, h, 5), DrainVerdict::Drop, "older seq");
        let answered = VictimView { fault_inflight: false, ..parked };
        assert_eq!(classify_drain(9, 3, answered, h, 5), DrainVerdict::Drop, "answered");
        let gone = VictimView { peer: PeerView::ABSENT, fault_seq: 0, fault_inflight: false };
        assert_eq!(classify_drain(9, 3, gone, h, 5), DrainVerdict::Drop, "reaped");
        let dying = VictimView {
            peer: PeerView { dying: true, ..parked.peer },
            ..parked
        };
        assert_eq!(classify_drain(9, 3, dying, h, 5), DrainVerdict::Drop, "dying");
        for st in [PeerState::Suspended, PeerState::Terminal, PeerState::Other] {
            let v = VictimView { peer: live(9, st), ..parked };
            assert_eq!(classify_drain(9, 3, v, h, 5), DrainVerdict::Drop, "{st:?}");
        }
        // D5 at drain time: the handler died between enqueue and drain.
        assert_eq!(
            classify_drain(9, 3, parked, live(6, PeerState::Other), 5),
            DrainVerdict::KillUndeliverable
        );
        assert_eq!(
            classify_drain(9, 3, parked, PeerView::ABSENT, 5),
            DrainVerdict::KillUndeliverable
        );
    }

    #[test]
    fn validate_bind_badge_rule_and_l3() {
        let v = (3usize, 30u64);
        let c = (4usize, 40u64);
        assert_eq!(validate_bind(v, c, true, 0x10, None), Ok(()));
        assert_eq!(validate_bind(v, c, false, 0, None), Ok(()), "clear is accepted");
        assert_eq!(validate_bind(v, c, true, 0, None), Err(FaultBindError::Badge));
        assert_eq!(validate_bind(v, c, false, 1, None), Err(FaultBindError::Badge));
        // L3: self-handler.
        assert_eq!(validate_bind(c, c, true, 1, None), Err(FaultBindError::Loop));
        // L3: 2-cycle — the caller's own route names the victim.
        assert_eq!(validate_bind(v, c, true, 1, Some(v)), Err(FaultBindError::Loop));
        // A stale incarnation of the victim is not a cycle.
        assert_eq!(validate_bind(v, c, true, 1, Some((3, 29))), Ok(()));
        // Clearing never loops.
        assert_eq!(validate_bind(c, c, false, 0, Some(c)), Ok(()));
    }

    #[test]
    fn queue_flag_coalesce_and_newest_wins() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        flush_queue();
        assert!(take_pending_fault_deliveries().is_empty(), "clear flag → empty take");
        assert!(queue_pending_fault_delivery(entry(2, 10, 1, 0x1)));
        assert!(queue_pending_fault_delivery(entry(3, 11, 1, 0x2)));
        // Same slot, newer seq: replaces (one entry per victim slot).
        assert!(queue_pending_fault_delivery(entry(2, 10, 2, 0x4)));
        assert_eq!(pending_fault_delivery_count(), 2);
        // Same slot, OLDER identity (a Defer re-queue): discarded, still true.
        assert!(queue_pending_fault_delivery(entry(2, 10, 1, 0x8)));
        // Same slot, newer incarnation: replaces.
        assert!(queue_pending_fault_delivery(entry(3, 12, 1, 0x10)));
        let work = take_pending_fault_deliveries();
        assert_eq!(work.len(), 2);
        let two = work.iter().find(|e| e.victim_idx == 2).unwrap();
        assert_eq!((two.victim_gen, two.seq, two.route.badge), (10, 2, 0x4));
        let three = work.iter().find(|e| e.victim_idx == 3).unwrap();
        assert_eq!((three.victim_gen, three.seq, three.route.badge), (12, 1, 0x10));
        assert_eq!(pending_fault_delivery_count(), 0);
        assert!(take_pending_fault_deliveries().is_empty());
    }

    #[test]
    fn queue_overflow_fails_closed_and_counts() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        flush_queue();
        for i in 0..PENDING_FAULT_DELIVERIES_MAX {
            assert!(queue_pending_fault_delivery(entry(i, 1, 1, 1)));
        }
        let before = pending_fault_deliveries_dropped();
        assert!(!queue_pending_fault_delivery(entry(PENDING_FAULT_DELIVERIES_MAX, 1, 1, 1)));
        assert_eq!(pending_fault_deliveries_dropped(), before + 1);
        // A coalescing push on a full queue still lands.
        assert!(queue_pending_fault_delivery(entry(0, 1, 2, 1)));
        assert_eq!(take_pending_fault_deliveries().len(), PENDING_FAULT_DELIVERIES_MAX);
        assert_eq!(PENDING_FAULT_DELIVERIES_MAX, 256);
    }

    // ------------------------------------------------------------------
    // SOURCE ANCHORS — the parked mechanism legs.
    // ------------------------------------------------------------------

    #[test]
    fn anchor_exception_hook_precedes_row26_and_never_takes_cap_space() {
        let src = read_anchor(INTERRUPTS).replace('\r', "");
        let hook = src
            .find("if let Some(handled) = route_user_fault(current_idx, frame)")
            .expect("route hook");
        let legacy = src.find("ADR-0005: the legacy fixed-slot-31").expect("legacy lookup");
        assert!(hook < legacy, "the row-91 route runs before the row-26 lookup");
        let gate = src.find("if frame.cs & 3 != 3 {").expect("L4 ring gate");
        assert!(gate < hook, "L4: kernel-mode faults never reach the route");
        let start = src.find("fn route_user_fault(").unwrap();
        let end = src[start..].find("\nfn handle_user_fault(").unwrap() + start;
        let body = &src[start..end];
        assert!(!body.contains("CAP_SPACE"), "no CAP_SPACE in exception context");
        assert!(body.contains("tcb.fault_seq = tcb.fault_seq.wrapping_add(1);"));
        assert!(body.contains("scheduler::is_designated_fault_handler(current_idx, generation)"));
        assert!(body.contains("fault_route::classify_fault(inflight, designated, route_handler)"));
        assert!(body.contains("scheduler::block_current(crate::sched::tcb::ThreadState::Faulted);"));
        // Re-aim (corr-exp-fault): park_current_killed() -> park_current_killed(generation, word) — F-EXPFAULT-REV-5 stamps KILLED inside the park hold.
        assert!(body.contains("scheduler::park_current_killed("));
        assert!(body.contains("(crate::syscall::EXIT_CLASS_KILLED << 32) | reason"));
    }

    #[test]
    fn anchor_scheduler_mechanism_and_clears() {
        let s = read_anchor(SCHED);
        assert!(s.contains(
            "const _: () = assert!(super::fault_route::PENDING_FAULT_DELIVERIES_MAX >= MAX_THREADS);"
        ));
        for f in [
            "pub fn drain_pending_fault_deliveries()",
            "pub(crate) fn fault_kill_parked(",
            "pub(crate) fn park_current_killed(", // Re-aim (corr-exp-fault): () -> (generation, status_word) — F-EXPFAULT-REV-5
            "pub(crate) fn is_designated_fault_handler(",
            "pub(crate) fn fault_peer_view(",
        ] {
            assert!(s.contains(f), "missing {f}");
        }
        let start = s.find("pub(crate) fn fault_kill_parked(").unwrap();
        let body = &s[start..start + 2200];
        assert!(body.contains("let _q = CORE_QUEUES[cpu].lock();"));
        for gate in [
            "entry.tcb.generation != generation",
            "entry.tcb.dying",
            "entry.tcb.fault_seq != seq",
            "!entry.tcb.fault_inflight",
            "entry.tcb.state != ThreadState::Faulted",
        ] {
            assert!(body.contains(gate), "kill gate {gate}");
        }
        let drain = &s[s.find("pub fn drain_pending_fault_deliveries()").unwrap()..];
        assert!(drain.contains("notif.signal_and_consume(entry.route.badge)"));
        assert!(drain.contains("DrainVerdict::Defer =>"));
        // Three `fault_inflight = false` clears outside the kill paths:
        // suspend (Faulted arm), suspend (Running arm), fault reply.
        assert!(s.matches("fault_inflight = false;").count() >= 5);
        let tcb = read_anchor(TCB);
        for f in ["fault_route: Option<", "fault_seq: u64", "fault_inflight: bool"] {
            assert!(tcb.contains(f), "tcb field {f}");
        }
    }

    #[test]
    fn anchor_dispatch_arm_and_drain_hook() {
        let m = read_anchor(MOD_RS);
        let start = m.find("SYS_TCB_SET_FAULT_NOTIFICATION => {").expect("row-91 arm");
        let body = &m[start..start + 6000];
        let order = [
            "lookup_typed_cptr",
            "ensure_tcb_target_isolation",
            "validate_bind",
            "SYS_ERR_FAULT_BADGE",
            "SYS_ERR_FAULT_LOOP",
        ];
        let mut last = 0usize;
        for needle in order {
            let at = body.find(needle).unwrap_or_else(|| panic!("arm lacks {needle}"));
            assert!(at >= last, "{needle} out of order");
            last = at;
        }
        assert!(body.contains("SYS_ERR_FAULT_DENIED"));
        let a = read_anchor(KERNEL_ABI);
        let hook = a
            .find("crate::sched::scheduler::drain_pending_fault_deliveries();")
            .expect("drain hook");
        let swap = a.find("if !PENDING_IRQ_DELIVERY_FLAG.swap(false").unwrap();
        assert!(hook < swap, "the fault drain rides the IRQ drain's points, first");
        let r = read_anchor(ROUTE);
        assert!(!r.contains("CAP_SPACE.lock"), "policy file takes no kernel lock");
        assert!(!r.contains("THREADS["), "policy file takes no THREADS slot");
        let libv = read_anchor(LIBV);
        assert!(libv.contains("pub fn tcb_set_fault_notification("));
    }

    // ------------------------------------------------------------------
    // BOOKKEEPING.
    // ------------------------------------------------------------------

    #[test]
    fn bookkeeping_docs_rows_and_admits() {
        for p in [ADR, AMENDMENT, SIDECAR] {
            assert!(anchor_path(p).exists(), "{p} missing");
        }
        let adr = read_anchor(ADR);
        assert!(adr.contains("Alternativas rejeitadas"));
        let contract = flat(&read_anchor(CONTRACT));
        assert!(contract.contains("### 3.9 Fault-notification block (91)"));
        assert!(contract.contains("SYS_ERR_FAULT_LOOP"));
        let freeze = flat(&read_anchor(FREEZE));
        for needle in [
            "| exp-fault (A-EXP-FAULT-1",
            "101 `pub const SYS_*` names over 92 rows",
            "92 dispatch arm-pattern members",
            "(92 members)",
            "**91** `SYS_TCB_SET_FAULT_NOTIFICATION` (A-EXP-FAULT-1)",
        ] {
            assert!(freeze.contains(&flat(needle)), "freeze doc names {needle}");
        }
        let track = read_anchor(TRACKER);
        assert!(track.lines().any(|l| l.starts_with("| exp-fault | `exp/fault-endpoints` |")));
        assert!(crate::successor_admits("pub mod r_exp_fault;"));
        assert!(crate::successor_admits("| exp-fault | `exp/fault-endpoints` |"));
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\npub mod r_exp_fault;\n"), "END decl");
        assert!(lib.contains("pub mod fault_route;"), "policy mount");
    }
}
