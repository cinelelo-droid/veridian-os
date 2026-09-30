//! Corrective leg `corr-exp-fault` - closure pins for the five findings
//! of `docs/reviews/REVIEW_EXP_FAULT.md` (REVISE - 0c/2M/2m/1n) on lane
//! `exp-fault` (A-EXP-FAULT-1, row 91 `SYS_TCB_SET_FAULT_NOTIFICATION`).
//!
//! The five `defect_*` pins in `r_rev_exp_fault.rs` go green unedited;
//! the pins here anchor the corrected shapes more tightly (order, gate
//! text, hold placement) and carry the host-executable legs:
//!
//! - F-EXPFAULT-REV-1 (M): per-entry IF=0 drain + IRQ-safe leaf push.
//! - F-EXPFAULT-REV-2 (m): lock-free L2 over `FAULT_HANDLER_MIRROR`,
//!   stamped in the route-write hold, cleared on kill/park/free.
//! - F-EXPFAULT-REV-3 (M): seq/Running-gated in-flight arm; resume
//!   clears `fault_inflight`.
//! - F-EXPFAULT-REV-4 (m): `FAULT_BIND_LOCK` spans the row-91 check
//!   and write.
//! - F-EXPFAULT-REV-5 (n): the exception kill stamps KILLED inside the
//!   `park_current_killed` hold.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::fault_route::{
        pending_fault_delivery_count, queue_pending_fault_delivery,
        take_pending_fault_deliveries, validate_bind, FaultBindError, FaultRoute,
        PendingFaultDelivery, FAULT_BIND_LOCK,
    };
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
    const ROUTE_RS: &str = "kernel/src/sched/fault_route.rs";
    const INTR_RS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const ADR: &str = "docs/adr/EXP-FAULT.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_EXP_FAULT.md";
    const LANE_DOC: &str = "docs/tracku/CORR_EXP_FAULT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-exp-fault.cmd.txt";
    const FREEZE_DOC: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect::<String>()
    }

    fn section<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let at = src.find(start).unwrap_or_else(|| panic!("{start} absent"));
        let rest = &src[at..];
        let off = rest
            .find(end)
            .unwrap_or_else(|| panic!("{end} absent after {start}"));
        &rest[..off + end.len()]
    }

    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or_else(|| panic!("needle absent: {needle}"))
    }

    fn route() -> FaultRoute {
        FaultRoute {
            notification: Capability::new(CapType::Notification, CapRights::WRITE, 0x77),
            badge: 0x40,
            handler_idx: 1,
            handler_gen: 10,
        }
    }

    fn entry(victim_idx: usize, victim_gen: u64, seq: u64) -> PendingFaultDelivery {
        PendingFaultDelivery {
            victim_idx,
            victim_gen,
            seq,
            route: route(),
        }
    }

    // -- F-EXPFAULT-REV-1 (M) ------------------------------------------
    #[test]
    fn corr_rev1_drain_entry_runs_if0_and_leaf_push_irq_safe() {
        let sched = read_anchor(SCHED_RS);
        let drain = flat(section(
            &sched,
            "pub fn drain_pending_fault_deliveries",
            "\n}\n",
        ));
        let dis = pos(&drain, "letirq_was_enabled=disable_interrupts();");
        let one = pos(&drain, "drain_one_fault_delivery(entry);");
        let rst = pos(&drain, "restore_interrupts(irq_was_enabled);");
        assert!(dis < one && one < rst, "per-entry IF=0 window out of order");
        assert!(
            drain.find("forentryinwork{").unwrap() < dis,
            "the window must be per entry, inside the loop"
        );
        let route = read_anchor(ROUTE_RS);
        let push = flat(section(&route, "pub fn queue_pending_fault_delivery", "\n}\n"));
        assert!(push.contains(
            "#[cfg(target_os=\"none\")]letqueued=crate::arch::x86_64::interrupts::without_interrupts(||push_locked(entry));"
        ));
        // The bare lock lives only in push_locked; the public entry
        // never locks the queue itself.
        assert!(!push.contains("PENDING_FAULT_DELIVERIES.lock()"));
        let adr = read_anchor(ADR);
        assert!(adr.contains("F-EXPFAULT-REV-1"));
        // The original D7 claim ("KV-U-1 does not apply because nothing
        // here is an ISR") is gone; the drain's IF=0 window is named.
        assert!(!adr.contains("KV-U-1 não se aplica porque nada aqui é ISR"));
        assert!(adr.contains("cada entrada com IF=0"));
    }

    /// Executable: the Defer re-queue path through the public push never
    /// lets an older entry overwrite a newer one, and the take drains it.
    #[test]
    fn corr_rev1_requeue_keeps_newest_entry_exec() {
        let _ = take_pending_fault_deliveries();
        if pending_fault_delivery_count() != 0 {
            let _ = queue_pending_fault_delivery(entry(0, 0, 0));
            let _ = take_pending_fault_deliveries();
        }
        assert_eq!(pending_fault_delivery_count(), 0);
        assert!(queue_pending_fault_delivery(entry(7, 20, 3)));
        assert!(queue_pending_fault_delivery(entry(7, 20, 2)), "older Defer re-queue");
        let work = take_pending_fault_deliveries();
        assert_eq!(work.len(), 1, "one entry per victim slot");
        assert_eq!((work[0].victim_gen, work[0].seq), (20, 3), "newest wins");
        assert!(take_pending_fault_deliveries().is_empty());
    }

    // -- F-EXPFAULT-REV-2 (m) ------------------------------------------
    #[test]
    fn corr_rev2_mirror_scan_stamp_and_clears() {
        let sched = read_anchor(SCHED_RS);
        assert!(sched.contains(
            "static FAULT_HANDLER_MIRROR: [AtomicU64; MAX_THREADS] = [const { AtomicU64::new(0) }; MAX_THREADS];"
        ));
        let l2 = flat(section(&sched, "pub(crate) fn is_designated_fault_handler", "\n}\n"));
        assert!(l2.contains("ifgeneration==0{returnfalse;}"));
        assert!(l2.contains("for(i,hint)inFAULT_HANDLER_MIRROR.iter().enumerate()"));
        let skip = pos(&l2, "hint.load(Ordering::Acquire)!=generation{continue;}");
        let lock = pos(&l2, "letslot=THREADS[i].lock();");
        assert!(skip < lock, "a miss must take no lock");
        assert!(!l2.contains("THREADS.iter()"));
        // A retire only fires when the route no longer names the handler.
        assert!(l2.contains(
            "if!names{let_=hint.compare_exchange(generation,0,Ordering::AcqRel,Ordering::Acquire);}"
        ));
        // Stamp inside the victim-route write hold of row 91.
        let m = read_anchor(MOD_RS);
        let arm = flat(section(&m, "SYS_TCB_SET_FAULT_NOTIFICATION => {", "Unknown syscall"));
        let write = pos(&arm, "tcb.fault_route=route;");
        let stamp = pos(&arm, "scheduler::set_fault_handler_mirror(target_idx,mirror_gen);");
        assert!(write < stamp && stamp < pos(&arm, "Some(true)"), "stamp outside the write hold");
        assert!(arm.contains("letmirror_gen=ifnotification.is_some(){caller_gen}else{0};"));
        // Clears: exception park, drain kill, slot free.
        for (start, needle) in [
            ("pub(crate) fn park_current_killed", "set_fault_handler_mirror(cur_idx,0);"),
            ("pub(crate) fn fault_kill_parked", "set_fault_handler_mirror(thread_idx,0);"),
        ] {
            assert!(flat(section(&sched, start, "\n}\n")).contains(needle), "{start}");
        }
        assert!(flat(&sched).contains("set_fault_handler_mirror(thread_idx,0);*thread=None;drop(thread);"));
    }

    // -- F-EXPFAULT-REV-3 (M) ------------------------------------------
    #[test]
    fn corr_rev3_gated_arm_precedes_queue_and_resume_clears() {
        let intr = read_anchor(INTR_RS).replace('\r', "");
        let body = flat(section(&intr, "fn route_user_fault", "fn handle_user_fault"));
        let gate = pos(
            &body,
            "letarm=tcb.fault_seq==seq&&tcb.state==crate::sched::tcb::ThreadState::Running;ifarm{tcb.fault_inflight=true;}",
        );
        let lost = pos(
            &body,
            "if!armed{scheduler::block_current(crate::sched::tcb::ThreadState::Faulted);returnSome(true);}",
        );
        let queue = pos(&body, "fault_route::queue_pending_fault_delivery(");
        assert!(gate < lost && lost < queue, "a lost arm must never queue");
        assert!(!body.contains("|tcb|tcb.fault_inflight=true)"), "unconditional arm is back");
        let sched = read_anchor(SCHED_RS);
        let resume = flat(section(&sched, "pub fn resume_thread", "\n}\n"));
        let ready = pos(&resume, "entry.tcb.state=ThreadState::Ready;");
        let clear = pos(&resume, "entry.tcb.fault_inflight=false;");
        let push = pos(&resume, "push_ready_back_inner(");
        assert!(ready < clear && clear < push, "the clear must land in the resume hold");
    }

    // -- F-EXPFAULT-REV-4 (m) ------------------------------------------
    #[test]
    fn corr_rev4_bind_lock_spans_check_and_write() {
        let m = read_anchor(MOD_RS);
        let arm = flat(section(&m, "SYS_TCB_SET_FAULT_NOTIFICATION => {", "Unknown syscall"));
        let lock = pos(&arm, "let_bind=crate::sched::fault_route::FAULT_BIND_LOCK.lock();");
        let read = pos(&arm, "scheduler::with_tcb_mut(caller_idx,");
        let check = pos(&arm, "validate_bind(");
        let write = pos(&arm, "tcb.fault_route=route");
        assert!(lock < read && read < check && check < write);
        assert!(!arm.contains("drop(_bind)"), "the bind hold must reach the write");
    }

    /// Executable: the bind lock is a real mutual-exclusion leaf, and a
    /// bind that runs after a first one sees its route (2-cycle refused).
    #[test]
    fn corr_rev4_bind_lock_serializes_exec() {
        let held = FAULT_BIND_LOCK.lock();
        assert!(FAULT_BIND_LOCK.try_lock().is_none(), "second bind must wait");
        // Bind A: handler 1 takes victim 2 (caller 1 has no route yet).
        assert_eq!(validate_bind((2, 20), (1, 10), true, 1, None), Ok(()));
        drop(held);
        let _held = FAULT_BIND_LOCK.lock();
        // Bind B, serialized after A: handler 2 for victim 1 - caller 2's
        // route now names 1 as its handler, so the 2-cycle is refused.
        assert_eq!(
            validate_bind((1, 10), (2, 20), true, 1, Some((1, 10))),
            Err(FaultBindError::Loop)
        );
    }

    // -- F-EXPFAULT-REV-5 (n) ------------------------------------------
    #[test]
    fn corr_rev5_kill_stamp_inside_park_hold() {
        let sched = read_anchor(SCHED_RS);
        let park = flat(section(&sched, "pub(crate) fn park_current_killed", "\n}\n"));
        assert!(park.starts_with("pub(crate)fnpark_current_killed(generation:u64,status_word:u64)"));
        let q = pos(&park, "letmutq=CORE_QUEUES[cpu].lock();");
        let t = pos(&park, "letmutcurrent_thread=THREADS[cur_idx].lock();");
        let stamp = pos(
            &park,
            "ifentry.tcb.generation==generation{record_exit_status(cur_idx,generation,status_word);}",
        );
        let switch = pos(&park, "pick_next_inner(");
        assert!(q < t && t < stamp && stamp < switch, "stamp must sit in the hold");
        let intr = read_anchor(INTR_RS).replace('\r', "");
        let body = flat(section(&intr, "fn route_user_fault", "fn handle_user_fault"));
        assert!(body.contains(
            "scheduler::park_current_killed(generation,(crate::syscall::EXIT_CLASS_KILLED<<32)|reason,);"
        ));
        assert!(!body.contains("record_exit_status("));
    }

    /// Wire contract: the corrective is record-class - the freeze doc
    /// carries a corr-exp-fault section 13 row naming the drifted arm.
    #[test]
    fn corr_freeze_record_row_names_the_arm() {
        let doc = read_anchor(FREEZE_DOC);
        let row = doc
            .lines()
            .find(|l| l.starts_with("| corr-exp-fault ("))
            .expect("corr-exp-fault section 13 row");
        assert!(row.contains("`kernel/src/syscall/mod.rs`"));
        assert!(row.contains("`SYS_TCB_SET_FAULT_NOTIFICATION`"));
        assert!(row.contains("record-class corrective"));
    }

    /// Bookkeeping: TRACK-U END row, sorted admits, END decl, artifacts,
    /// and the review addendum closes all five findings.
    #[test]
    fn tracker_census_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .count();
        assert_eq!(rows, 547, "TRACK-U `| ` census drifted");
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("TRACK-U row");
        assert!(
            last_row.starts_with("| corr-exp-fault |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_corr_exp_fault\""), "MODS missing the corr mod admit");
        assert!(lib.contains("\"| corr-exp-fault |\""), "ROWS missing the corr ledger admit");
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap()
            .trim_start();
        assert!(
            last_mod == "pub mod r_corr_exp_fault;" || successor_admits(last_mod),
            "own decl not at lib.rs END: {last_mod}"
        );
        for p in [LANE_DOC, SIDECAR] {
            assert!(anchor_path(p).exists(), "{p} absent");
        }
        let review = read_anchor(REVIEW_DOC);
        let addendum = &review[pos(&review, "## Corrective addendum (corr-exp-fault)")..];
        for n in 1..=5 {
            assert!(
                addendum.contains(&format!("F-EXPFAULT-REV-{n}")),
                "addendum misses F-EXPFAULT-REV-{n}"
            );
        }
        assert!(addendum.contains("zero edits to the five `defect_*` pins"));
    }
}
