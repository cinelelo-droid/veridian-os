//! Review leg `rev-exp-fault` - hostile self-review pins for lane
//! `exp-fault` @`f2789608e` (amendment A-EXP-FAULT-1:
//! `SYS_TCB_SET_FAULT_NOTIFICATION` row 91 - a victim TCB's ring-3
//! faults signal a Notification + badge of a live handler; deferred
//! drain; `SYS_ERR_FAULT_*` band `MAX-26..28`; review doc
//! `docs/reviews/REVIEW_EXP_FAULT.md`).
//!
//! Verdict REVISE - 0c/2M/2m/1n. Defect pins (`defect_*`) assert the
//! FIXED shape and are expected-red on the lane tip:
//!
//! - F-EXPFAULT-REV-1 (M): the drain runs IF=1 on the reclaim thread
//!   and takes the leaf queue (Defer re-queue) and `THREADS`/`CAP_SPACE`
//!   bare; a same-CPU preemption inside those holds followed by a routed
//!   ring-3 fault spins the IF=0 exception forever.
//! - F-EXPFAULT-REV-2 (m): the L2 designated-handler check takes every
//!   `THREADS[i]` lock on every ring-3 fault (widens the inherited IF=1
//!   reclaim-thread exposure from `THREADS[cur]` to every slot).
//! - F-EXPFAULT-REV-3 (M): `fault_inflight` is armed in a second,
//!   unconditional hold; a suspend in the window leaves a stale mark,
//!   and `resume_thread` never clears it - the resumed re-fault is
//!   killed `FAULT_LOOP`.
//! - F-EXPFAULT-REV-4 (m): the row-91 2-cycle check and the route write
//!   are separate holds - two concurrent binds build a 2-cycle.
//! - F-EXPFAULT-REV-5 (n): the exception-time kill records the KILLED
//!   status outside `park_current_killed`'s hold.

#[cfg(test)]
mod tests {
    use crate::fault_route::{
        classify_drain, classify_fault, validate_bind, DrainVerdict, FaultBindError,
        FaultVerdict, PeerState, PeerView, VictimView,
    };
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
    const ROUTE_RS: &str = "kernel/src/sched/fault_route.rs";
    const INTR_RS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const ADR: &str = "docs/adr/EXP-FAULT.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_EXP_FAULT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-exp-fault.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect::<String>()
    }

    /// Source slice from `start` to the first `end` marker after it.
    fn section<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let at = src.find(start).unwrap_or_else(|| panic!("{start} absent"));
        let rest = &src[at..];
        let off = rest
            .find(end)
            .unwrap_or_else(|| panic!("{end} absent after {start}"));
        &rest[..off + end.len()]
    }

    fn row91_arm(src: &str) -> String {
        flat(section(
            src,
            "SYS_TCB_SET_FAULT_NOTIFICATION => {",
            "Unknown syscall",
        ))
    }

    fn live(generation: u64, state: PeerState) -> PeerView {
        PeerView {
            present: true,
            generation,
            dying: false,
            state,
        }
    }

    // -- F-EXPFAULT-REV-1 (M): drain IF=1 holders vs the IF=0 push -----
    #[test]
    fn defect_M_expfault_rev1_drain_runs_if0() {
        let sched = read_anchor(SCHED_RS);
        let drain = section(&sched, "pub fn drain_pending_fault_deliveries", "\n}\n");
        assert!(
            drain.contains("disable_interrupts()") && drain.contains("restore_interrupts("),
            "F-EXPFAULT-REV-1: the drain takes THREADS/CAP_SPACE/the leaf queue with the \
             caller's IF (IF=1 on the reclaim thread)"
        );
        let route = read_anchor(ROUTE_RS);
        let push = section(&route, "pub fn queue_pending_fault_delivery", "\n}\n");
        assert!(
            push.contains("without_interrupts"),
            "F-EXPFAULT-REV-1: the leaf queue is taken bare - an IF=1 holder can be \
             preempted under it"
        );
        let adr = read_anchor(ADR);
        assert!(
            adr.contains("F-EXPFAULT-REV-1"),
            "F-EXPFAULT-REV-1: ADR D7 still claims no inversion against IF=1 holders"
        );
    }

    // -- F-EXPFAULT-REV-2 (m): L2 scan takes every THREADS lock ---------
    #[test]
    fn defect_m_expfault_rev2_l2_scan_lock_free() {
        let sched = read_anchor(SCHED_RS);
        let l2 = section(&sched, "pub(crate) fn is_designated_fault_handler", "\n}\n");
        assert!(
            l2.contains("FAULT_HANDLER_MIRROR") && !l2.contains("THREADS.iter()"),
            "F-EXPFAULT-REV-2: L2 still locks every THREADS slot in exception context"
        );
        let arm = row91_arm(&read_anchor(MOD_RS));
        assert!(
            arm.contains("set_fault_handler_mirror("),
            "F-EXPFAULT-REV-2: the bind does not publish the handler mirror"
        );
    }

    // -- F-EXPFAULT-REV-3 (M): check-then-arm window --------------------
    #[test]
    fn defect_M_expfault_rev3_inflight_armed_with_seq_gate() {
        let intr = read_anchor(INTR_RS);
        let route = flat(section(&intr, "fn route_user_fault", "fn handle_user_fault"));
        assert!(
            route.contains("tcb.fault_seq==seq&&tcb.state==crate::sched::tcb::ThreadState::Running"),
            "F-EXPFAULT-REV-3: fault_inflight is armed without re-checking the fault's seq \
             and the Running state"
        );
        let sched = read_anchor(SCHED_RS);
        let resume = section(&sched, "pub fn resume_thread", "\n}\n");
        assert!(
            resume.contains("fault_inflight = false"),
            "F-EXPFAULT-REV-3: resume leaves a stale fault_inflight - the re-fault is killed \
             FAULT_LOOP"
        );
    }

    // -- F-EXPFAULT-REV-4 (m): bind TOCTOU -------------------------------
    #[test]
    fn defect_m_expfault_rev4_bind_serialized() {
        let route = read_anchor(ROUTE_RS);
        assert!(
            route.contains("pub static FAULT_BIND_LOCK"),
            "F-EXPFAULT-REV-4: no bind serialization lock"
        );
        let arm = row91_arm(&read_anchor(MOD_RS));
        let lock = arm.find("FAULT_BIND_LOCK.lock()");
        let check = arm.find("validate_bind(");
        let write = arm.find("tcb.fault_route=route");
        assert!(
            matches!((lock, check, write), (Some(l), Some(c), Some(w)) if l < c && c < w),
            "F-EXPFAULT-REV-4: the 2-cycle check and the route write are not under one \
             bind hold"
        );
    }

    // -- F-EXPFAULT-REV-5 (n): kill record outside the park hold -------
    #[test]
    fn defect_n_expfault_rev5_kill_record_inside_park_hold() {
        let intr = read_anchor(INTR_RS);
        let route = section(&intr, "fn route_user_fault", "fn handle_user_fault");
        assert!(
            !route.contains("record_exit_status("),
            "F-EXPFAULT-REV-5: the exception kill records KILLED before the park hold"
        );
        let sched = read_anchor(SCHED_RS);
        let park = section(&sched, "pub(crate) fn park_current_killed", "\n}\n");
        assert!(
            park.contains("record_exit_status("),
            "F-EXPFAULT-REV-5: park_current_killed does not stamp the record inside its hold"
        );
    }

    // -- Axis pins (verified dispositions, green on the lane tip) -------

    /// Axis 2: a re-fault while in flight is killed, never re-delivered;
    /// a designated handler's fault is killed.
    #[test]
    fn axis_no_recursion_refault_and_handler_fault_kill() {
        let h = Some((live(7, PeerState::Other), 7));
        assert_eq!(classify_fault(true, false, h), FaultVerdict::KillLoop);
        assert_eq!(classify_fault(false, true, h), FaultVerdict::KillLoop);
        assert_eq!(classify_fault(false, true, None), FaultVerdict::KillLoop);
        assert_eq!(classify_fault(false, false, h), FaultVerdict::Deliver);
    }

    /// Axis 3/4: a stale entry (older seq, recycled gen, answered,
    /// suspended) drops; a dead handler at drain time kills.
    #[test]
    fn axis_drain_gates_and_dead_handler() {
        let victim = |generation, seq, inflight, state| VictimView {
            peer: live(generation, state),
            fault_seq: seq,
            fault_inflight: inflight,
        };
        let h = live(9, PeerState::Other);
        assert_eq!(
            classify_drain(3, 5, victim(3, 5, true, PeerState::Faulted), h, 9),
            DrainVerdict::Signal
        );
        assert_eq!(
            classify_drain(3, 5, victim(3, 6, true, PeerState::Faulted), h, 9),
            DrainVerdict::Drop
        );
        assert_eq!(
            classify_drain(3, 5, victim(4, 5, true, PeerState::Faulted), h, 9),
            DrainVerdict::Drop
        );
        assert_eq!(
            classify_drain(3, 5, victim(3, 5, false, PeerState::Faulted), h, 9),
            DrainVerdict::Drop
        );
        assert_eq!(
            classify_drain(3, 5, victim(3, 5, true, PeerState::Suspended), h, 9),
            DrainVerdict::Drop
        );
        assert_eq!(
            classify_drain(3, 5, victim(3, 5, true, PeerState::Running), h, 9),
            DrainVerdict::Defer
        );
        assert_eq!(
            classify_drain(3, 5, victim(3, 5, true, PeerState::Faulted), h, 10),
            DrainVerdict::KillUndeliverable
        );
        assert_eq!(
            classify_drain(3, 5, victim(3, 5, true, PeerState::Faulted), PeerView::ABSENT, 9),
            DrainVerdict::KillUndeliverable
        );
    }

    /// Axis 2 (L3), sequential case: self and 2-cycle refused.
    #[test]
    fn axis_bind_sequential_loop_refusal() {
        assert_eq!(
            validate_bind((1, 10), (1, 10), true, 1, None),
            Err(FaultBindError::Loop)
        );
        assert_eq!(
            validate_bind((2, 20), (1, 10), true, 1, Some((2, 20))),
            Err(FaultBindError::Loop)
        );
        assert_eq!(validate_bind((2, 20), (1, 10), true, 1, None), Ok(()));
    }

    /// Axis 1 (L4): kernel-mode faults are never routed.
    #[test]
    fn axis_kernel_mode_fault_never_routed() {
        let intr = read_anchor(INTR_RS);
        let body = flat(section(&intr, "fn handle_user_fault", "route_user_fault(current_idx"));
        assert!(body.contains("ifframe.cs&3!=3{returnfalse;}"));
    }

    /// Bookkeeping: TRACK-U carries this review's END row, the lib.rs
    /// admits sit sorted with the END decl, the artifacts exist.
    #[test]
    fn tracker_census_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .count();
        assert_eq!(rows, 547 /* Re-aim (corr-exp-fault): 546 -> 547 — +1 corr-exp-fault END row */, "TRACK-U `| ` census drifted");
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("TRACK-U row");
        assert!(
            last_row.starts_with("| rev-exp-fault |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_rev_exp_fault\""), "MODS missing the review mod admit");
        assert!(lib.contains("\"| rev-exp-fault |\""), "ROWS missing the review ledger admit");
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap()
            .trim_start();
        assert!(
            last_mod == "pub mod r_rev_exp_fault;" || successor_admits(last_mod),
            "own decl not at lib.rs END: {last_mod}"
        );
        assert!(anchor_path(REVIEW_DOC).exists(), "review doc absent");
        assert!(anchor_path(SIDECAR).exists(), "review sidecar absent");
    }
}
