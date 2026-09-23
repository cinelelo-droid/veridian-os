//! Lane `sch-rev-1` (review/sch-1): adversarial + fidelity review pins
//! for merged `a-sch-corr` (the audit-sched-1 corrective — merge
//! `d61a0c75` + pin-fix `26432d7f`). Source-anchor assertions per
//! convention: the verified-good invariants the corrective landed
//! (recorded insert level, identity-bound purges, pop refusal,
//! commit disarms, delete-before-consume, cancel arm, usize::MAX
//! sentinel, front requeues), the review's own findings' anchors
//! (F-SCH-REV-1-1..6), the report's shape, and the ledger position.
//! Review lanes never touch source — these pins freeze post-review
//! truth per the pin lifecycle.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/sch-rev-1.cmd.txt";
    const REPORT: &str = "docs/reviews/REV-SCH-1.md";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const EP: &str = "kernel/src/ipc/endpoint.rs";
    const NOTIF: &str = "kernel/src/ipc/notification.rs";
    const SYS: &str = "kernel/src/syscall/mod.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const INTR: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_sched_audit1.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn u_ledger() -> String {
        read_anchor(TRACK_U)
            .split("\n## U-ledger\n")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    /// Verified-good — F-SCH-1-1: the recorded insert level is the
    /// only consult; the gate is gone; both push arms stamp it
    /// post-PI-placement.
    #[test]
    fn rev1_f_sch_1_1_recorded_level_unconditional() {
        let tcb = flat(&read_anchor(TCB));
        assert!(
            tcb.contains("pubready_pri:u8,"),
            "ready_pri moved or was removed"
        );
        assert!(
            !tcb.contains("#[cfg(feature=\"pi-inheritance\")]pubready_pri:u8"),
            "ready_pri is cfg-gated — F-SCH-1-1 regressed"
        );
        let sched = flat(&read_anchor(SCHED));
        let rm = sched
            .find("pub(crate)fnremove_from_ready_queues_inner")
            .expect("remove_from_ready_queues_inner gone");
        let rm_body = &sched[rm..(rm + 1600).min(sched.len())];
        assert!(
            rm_body.contains("entry.tcb.ready_priasusize"),
            "removal lost the recorded-level consult"
        );
        assert!(
            !rm_body.contains("entry.tcb.priorityasusize"),
            "removal consults live priority — F-SCH-1-1 regressed"
        );
        let sp = sched.find("pubfnset_thread_priority").expect("set_thread_priority gone");
        let sp_body = &sched[sp..(sp + 2600).min(sched.len())];
        assert!(
            sp_body.find("entry.tcb.priority=new_priority;").unwrap()
                < sp_body.find("remove_from_ready_queues_inner(&mutq,thread_idx);").unwrap(),
            "set_thread_priority order changed — re-derive F-SCH-1-1"
        );
    }

    /// Verified-good — F-SCH-1-2 machinery: identity tuples, the
    /// expected-vs-live gate, consume-side unlink floor, foreign-bound
    /// remove refusal, honest drop census.
    #[test]
    fn rev1_f_sch_1_2_identity_machinery_holds() {
        let sched = flat(&read_anchor(SCHED));
        for needle in [
            "pubdeferred_ipc_purge:[(usize,Option<BlockedOn>);MAX_DEFERRED_IPC_PURGE]",
            "letmutipc_timeouts:[(usize,Option<BlockedOn>);8]=[(0,None);8];",
            "letmutpurge_backlog:[(usize,Option<BlockedOn>);MAX_DEFERRED_IPC_PURGE+8]",
            "ipc_timeouts[*ipc_timeout_count]=(thread_idx,marked_blocked_on);",
            "pubstaticDROPPED_IPC_PURGES:AtomicU64",
        ] {
            assert!(sched.contains(needle), "identity anchor `{needle}` moved");
        }
        for take in ["pubfntake_ipc_timeout()->bool", "pubfntake_ipc_object_destroyed()->bool"] {
            let ts = sched.find(take).expect("consume fn gone");
            let body = &sched[ts..(ts + 1800).min(sched.len())];
            assert!(
                body.contains("crate::cap::space::remove_thread_from_ipc_queues(idx);"),
                "{take} lost the consume-side unlink"
            );
        }
        let space = flat(&read_anchor(SPACE));
        let ps = space.find("fnpurge_ipc_waiter").expect("purge_ipc_waiter gone");
        let pb = &space[ps..(ps + 1400).min(space.len())];
        for needle in [
            "letSome(expected)=expectedelse{return};",
            "iflive!=Some(Some(expected)){return;}",
            "BlockedOn::Endpoint(handle)=>",
            "BlockedOn::Notification(handle)=>",
        ] {
            assert!(pb.contains(needle), "purge gate `{needle}` moved");
        }
        for obj in [EP, NOTIF] {
            let src = flat(&read_anchor(obj));
            let rs = src.find("pubfnremove_thread").expect("remove_thread gone");
            let rb = &src[rs..(rs + 900).min(src.len())];
            assert!(
                rb.contains("Some(Some(bound))if!self.is_bound_here(Some(bound))=>returnfalse,"),
                "{obj} remove_thread lost the foreign-bound refusal"
            );
        }
    }

    /// Verified-good — pop refusal + minors dispositions all hold.
    #[test]
    fn rev1_pop_refusal_and_minors_hold() {
        let ep = flat(&read_anchor(EP));
        assert!(
            ep.matches("self.is_bound_here(entry.tcb.blocked_on)").count() >= 6,
            "an is_bound_here consult is missing"
        );
        assert!(
            ep.matches("if!bound_here{").count() >= 4,
            "a refuse arm is missing"
        );
        // The refuse arm sheds only the cursor — never writes the
        // refused node's links.
        let pop = ep.find("pubfnpop_send(&mutself)").expect("pop_send gone");
        let pb = &ep[pop..(pop + 3600).min(ep.len())];
        let rs = pb.find("if!bound_here{ifletSome").expect("cursor-shed arm missing");
        let arm = &pb[rs..rs + 400];
        let arm = &arm[..arm.find("continue;").expect("the refuse arm lost its continue")];
        assert!(!arm.contains("entry.tcb.prev_blocked=None;"), "refuse arm clears foreign links");
        assert!(!arm.contains("entry.tcb.blocked_on=None;"), "refuse arm clears foreign binding");

        let sched = flat(&read_anchor(SCHED));
        for gate in ["pubfncommit_pending_ipc", "pubfncommit_reply_link"] {
            let gs = sched.find(gate).expect("commit gate gone");
            let body = &sched[gs..(gs + 1200).min(sched.len())];
            assert!(body.contains("entry.tcb.ipc_deadline=0;"), "{gate} lost the disarm");
        }
        let space = flat(&read_anchor(SPACE));
        let ds = space.find("fnipc_deposit_and_commit").expect("deposit+commit gone");
        let db = &space[ds..(ds + 2800).min(space.len())];
        assert!(db.contains("tcb.ipc_deadline=0;"), "deposit+commit lost the disarm");
        // delete-before-consume.
        let rs2 = sched.find("fnreap_exited_thread").expect("reap_exited_thread gone");
        let rb2 = &sched[rs2..(rs2 + 2600).min(sched.len())];
        assert!(
            rb2.find("ifdelete_thread(thread_idx).is_err(){return;}").unwrap()
                < rb2.find("*slot=(usize::MAX,crate::mm::address::PhysAddr::ZERO,0,false);").unwrap(),
            "reap order changed — re-derive F-SCH-1-4"
        );
        // suspend arms cancel on IPC blocks; typed error on the wire.
        let ss = sched.find("pubfnsuspend_thread").expect("suspend_thread gone");
        let sb = &sched[ss..(ss + 2400).min(sched.len())];
        assert!(sb.contains("entry.tcb.ipc_wait_cancelled=true;"), "suspend lost the cancel arm");
        let sys = flat(&read_anchor(SYS));
        assert!(
            sys.matches("ifipc_wait_cancelled(){returnSYS_ERR_IPC_CANCELLED;}").count() >= 10,
            "a blocked arm lost the typed cancel"
        );
        assert!(sys.contains("ep.push_recv_front(rx_idx);"), "front requeue moved");
        assert!(!sys.contains("ep.push_recv(rx_idx);"), "tail requeue survives");
        // usize::MAX sentinel at record + sweep.
        let rec = sched.find("pubfnrecord_pending_exit").expect("record_pending_exit gone");
        let recb = &sched[rec..(rec + 500).min(sched.len())];
        assert!(recb.contains("ifslot.0==usize::MAX"), "sentinel regressed to idx-0");
        assert!(sched.contains("slot.0!=usize::MAX"), "sweep sentinel moved");
    }

    /// F-SCH-REV-1-1 — the append side splices through unvalidated
    /// head/tail cursors: the tail-append writes `tail.next` with no
    /// `is_bound_here` on the cursor node, and the head-prepend writes
    /// `head.prev` identically — on endpoint AND notification.
    #[test]
    fn rev1_f_sch_rev_1_1_append_writes_through_unvalidated_cursors() {
        let ep = flat(&read_anchor(EP));
        // The arm-local window: `prepare_waiter` (the only bound-check
        // in a push body) ends before the cursor-write arm — bound the
        // negative check to the arm itself.
        for (func, cursor, write) in [
            ("pubfnpush_recv(&mutself", "ifletSome(tail_idx)=self.recv_tail{", "entry.tcb.next_blocked=Some(thread_idx);"),
            ("pubfnpush_recv_front(&mutself", "ifletSome(head_idx)=self.recv_head{", "entry.tcb.prev_blocked=Some(thread_idx);"),
            ("pubfnpush_send_front(&mutself", "ifletSome(head_idx)=self.send_head{", "entry.tcb.prev_blocked=Some(thread_idx);"),
        ] {
            let f = ep.find(func).unwrap_or_else(|| panic!("{func} gone"));
            let fb = &ep[f..(f + 1600).min(ep.len())];
            let arm_at = fb.find(cursor).unwrap_or_else(|| panic!("{func} cursor arm moved"));
            let arm = &fb[arm_at..(arm_at + 400).min(fb.len())];
            assert!(
                arm.contains(write),
                "{func} lost its cursor write `{write}`"
            );
            assert!(
                !arm.contains("is_bound_here"),
                "{func} gained a bound consult on the cursor — F-SCH-REV-1-1 arm gone"
            );
        }
        // notification tail append — same unvalidated splice.
        let notif = flat(&read_anchor(NOTIF));
        let pw = notif.find("fnpush_wait(&mutself").expect("push_wait gone");
        let pwb = &notif[pw..(pw + 1400).min(notif.len())];
        let arm_at = pwb
            .find("ifletSome(tail_idx)=self.tail{")
            .expect("push_wait's tail arm moved");
        let arm = &pwb[arm_at..(arm_at + 400).min(pwb.len())];
        assert!(
            arm.contains("entry.tcb.next_blocked=Some(thread_idx);"),
            "push_wait's tail-append moved"
        );
        assert!(
            !arm.contains("is_bound_here"),
            "push_wait gained a bound consult on the tail cursor"
        );
        // remove_from_queue splices the target's neighbours
        // unconditionally — the second-order arm.
        let rq = ep.find("fnremove_from_queue").expect("remove_from_queue gone");
        let rq_end = ep[rq + 1..]
            .find("pubfnremove_thread")
            .map(|e| rq + 1 + e)
            .expect("remove_from_queue's end moved");
        let rqb = &ep[rq..rq_end];
        assert!(
            rqb.contains("entry.tcb.next_blocked=next;")
                && rqb.contains("entry.tcb.prev_blocked=prev;"),
            "remove_from_queue's neighbour splice moved"
        );
        assert!(
            !rqb.contains("is_bound_here"),
            "remove_from_queue gained a neighbour bound consult — second-order arm gone"
        );
    }

    /// F-SCH-REV-1-2 — the pi-order refuse arm returns `None` without
    /// advancing the cursor: `select_max_effective` picks the
    /// foreign-bound max node every time.
    #[test]
    fn rev1_f_sch_rev_1_2_pi_order_refusal_wedges() {
        let ep = flat(&read_anchor(EP));
        // Both pop bodies: select-then-refuse-without-advance.
        assert!(
            ep.matches("letidx=Self::select_max_effective(").count() >= 2,
            "the pi-order selection arm moved"
        );
        assert!(
            ep.matches("if!bound_here{returnNone;}").count() >= 2,
            "the refuse-without-advance arm moved — F-SCH-REV-1-2 re-derive"
        );
    }

    /// F-SCH-REV-1-3 — the fault-forward installs `pending_ipc`
    /// directly with no `ipc_deadline` disarm and no generation/state
    /// gate.
    #[test]
    fn rev1_f_sch_rev_1_3_fault_forward_missed_disarm() {
        let intr = flat(&read_anchor(INTR));
        let fs = intr
            .find("tcb.pending_ipc=Some(crate::sched::tcb::PendingIpc{")
            .expect("fault-forward pending install moved");
        let body = &intr[fs..(fs + 1400).min(intr.len())];
        assert!(
            body.contains("unblock_thread(receiver_idx);"),
            "the fault-forward unblock moved"
        );
        assert!(
            !body.contains("ipc_deadline=0"),
            "fault-forward gained a deadline disarm — F-SCH-REV-1-3 arm gone"
        );
        assert!(
            !body.contains("tcb.generation=="),
            "fault-forward gained a generation gate — re-derive F-SCH-REV-1-3"
        );
    }

    /// F-SCH-REV-1-4 — the cancel flag is armable post-commit:
    /// suspend marks it on the blocked states; the consume clears a
    /// committed `pending_ipc`; the commit leg's disarm covers only
    /// `ipc_deadline`.
    #[test]
    fn rev1_f_sch_rev_1_4_cancel_armable_post_commit() {
        let sched = flat(&read_anchor(SCHED));
        // take_ipc_wait_cancelled clears pending_ipc — the asymmetric
        // consume over a committed delivery.
        let ts = sched
            .find("pubfntake_ipc_wait_cancelled()->bool")
            .expect("take_ipc_wait_cancelled gone");
        let tb = &sched[ts..(ts + 1200).min(sched.len())];
        assert!(
            tb.contains("entry.tcb.pending_ipc=None;"),
            "the cancel consume no longer clears pending — re-derive F-SCH-REV-1-4"
        );
        // The commit leg's disarm is deadline-only — no cancel-flag
        // consult in the leg.
        let space = flat(&read_anchor(SPACE));
        let ls = space.find("fnipc_deposit_commit_leg").expect("deposit leg gone");
        let lb = &space[ls..(ls + 3600).min(space.len())];
        assert!(
            lb.contains("tcb.ipc_deadline=0;"),
            "the leg's deadline disarm moved"
        );
        assert!(
            !lb.contains("ipc_wait_cancelled"),
            "the commit leg gained a cancel consult — re-derive F-SCH-REV-1-4"
        );
    }

    /// F-SCH-REV-1-5 — the tautological `count() >= 0` disjunct lives
    /// in the audit pin (dead assertion surface).
    #[test]
    fn rev1_f_sch_rev_1_5_tautological_pin_arm() {
        let pins = flat(&read_anchor(AUDIT_PINS));
        assert!(
            pins.contains("sched.matches(\"assigned_cpu:0,\").count()>=0"),
            "the tautological disjunct was fixed — remove F-SCH-REV-1-5"
        );
    }

    /// F-SCH-REV-1-6 — the purge tuple keys on (tid, object) only:
    /// no `ipc_wait_seq` in the deferred tuple or the purge gate, so a
    /// same-object re-arm inside the deferral window is cut.
    #[test]
    fn rev1_f_sch_rev_1_6_purge_keyed_on_object_not_wait_instance() {
        let sched = flat(&read_anchor(SCHED));
        assert!(
            sched.contains("purge_ipc_waiter(idx,expected)"),
            "the purge callsite shape moved"
        );
        let space = flat(&read_anchor(SPACE));
        let ps = space.find("fnpurge_ipc_waiter").expect("purge_ipc_waiter gone");
        let pb = &space[ps..(ps + 1600).min(space.len())];
        assert!(
            pb.contains("iflive!=Some(Some(expected)){return;}"),
            "the expected-vs-live gate moved"
        );
        assert!(
            !pb.contains("wait_seq"),
            "the purge gate gained a wait_seq consult — F-SCH-REV-1-6 arm gone"
        );
    }

    /// Report shape — verdict line, severities, all six finding ids,
    /// the section skeleton per REV-CAP-1 convention.
    #[test]
    fn rev1_report_shape() {
        let report = read_anchor(REPORT);
        assert!(report.contains("# REV-SCH-1"), "report title moved");
        assert!(report.contains("sch-rev-1"), "lane id moved");
        assert!(report.contains("Verdict: **REVISE**"), "verdict line moved");
        assert!(report.contains("0c/1M/3m/2n"), "severity counts moved");
        assert!(
            report.contains("merge `d61a0c75`") && report.contains("`26432d7f`"),
            "the reviewed merge/pin-fix commits moved"
        );
        for id in [
            "F-SCH-REV-1-1", "F-SCH-REV-1-2", "F-SCH-REV-1-3",
            "F-SCH-REV-1-4", "F-SCH-REV-1-5", "F-SCH-REV-1-6",
        ] {
            assert!(report.contains(id), "finding {id} missing from the report");
        }
        for section in [
            "## Findings",
            "## Per-fix verdicts",
            "## Evidence record",
        ] {
            assert!(report.contains(section), "report missing `{section}`");
        }
        let report_flat = flat(&report);
        assert!(
            report_flat.contains("findingsarereported,neverfixed"),
            "the review-lane convention line moved"
        );
        // Per-fix dispositions all present.
        for fix in ["F-SCH-1-1", "F-SCH-1-2", "F-SCH-1-3", "F-SCH-1-4", "A-SCH-1-1", "A-SCH-1-2", "A-SCH-1-3"] {
            assert!(report.contains(fix), "report missing disposition for {fix}");
        }
    }

    /// The `| sch-rev-1 |` row is the LAST row of `## U-ledger`
    /// (successor-family whitelist admits only lane rows after it)
    /// and the sidecar exists at the convention path carrying its
    /// fields.
    #[test]
    fn rev1_ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.trim_start().starts_with('|'))
            .collect();
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| sch-rev-1 |"))
            .expect("the sch-rev-1 ledger row is missing");
        for next_row in &rows[pos + 1..] {
            assert!(
                next_row.starts_with("| audit-")
                    || next_row.starts_with("| a-")
                    || next_row.starts_with("| cap-")
                    || next_row.starts_with("| i")
                    || next_row.starts_with("| u")
                    || next_row.starts_with("| U")
                    || next_row.starts_with("| contrib")
                    || next_row.starts_with("| corr")
                    || next_row.starts_with("| mem-"),
                "an unexpected U-ledger row follows sch-rev-1: {next_row:?}"
            );
        }
        let row = rows[pos];
        assert!(row.contains("REV-SCH-1.md"), "the row lost its report link");
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "sch-rev-1",
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: review/sch-1",
            "SCOPE:",
            "VERDICT:",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }
}
