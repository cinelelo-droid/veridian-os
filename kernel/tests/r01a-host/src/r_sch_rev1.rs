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
        // Re-aim (sch-r1-corr): F-SCH-REV-1-6 resolved — every purge
        // tuple now carries the `ipc_block_seq` wait instance captured
        // at mark time alongside the object binding.
        for needle in [
            "pubdeferred_ipc_purge:[(usize,Option<BlockedOn>,u64);MAX_DEFERRED_IPC_PURGE]",
            "letmutipc_timeouts:[(usize,Option<BlockedOn>,u64);8]=[(0,None,0);8];",
            "letmutpurge_backlog:[(usize,Option<BlockedOn>,u64);MAX_DEFERRED_IPC_PURGE+8]",
            "ipc_timeouts[*ipc_timeout_count]=(thread_idx,marked_blocked_on,marked_block_seq);",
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
        let pb = &space[ps..(ps + 1600).min(space.len())];
        // Re-aim (sch-r1-corr): the expected-vs-live gate now keys the
        // (binding, wait-instance) pair — F-SCH-REV-1-6 resolved.
        for needle in [
            "letSome(expected)=expectedelse{return};",
            "iflive!=Some((Some(expected),expected_seq)){return;}",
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
            rb2.find("ifdelete_thread_reaping(thread_idx,Some(thread_generation)).is_err(){return;}").unwrap()
                < rb2.find("*slot=(usize::MAX,crate::mm::address::PhysAddr::ZERO,0,false);").unwrap(),
            "reap order changed — re-derive F-SCH-1-4"
        );
        // suspend arms cancel on IPC blocks; typed error on the wire.
        let ss = sched.find("pubfnsuspend_thread").expect("suspend_thread gone");
        let sb = &sched[ss..(ss + 4200).min(sched.len())];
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

    /// F-SCH-REV-1-1 — RESOLVED (sch-r1-corr). The append side now
    /// consults identity before writing through a cursor: every push
    /// arm gates on `cursor_bound_here` and falls back to a bounded
    /// read-only scan for a bound-here anchor — never a splice through
    /// a foreign node.
    #[test]
    fn rev1_f_sch_rev_1_1_append_writes_through_unvalidated_cursors() {
        let ep = flat(&read_anchor(EP));
        // Re-aim (sch-r1-corr): the cursor gate + refuse-and-scan
        // helpers exist, and every push arm routes the write through
        // the validated anchor.
        assert!(
            ep.contains("fncursor_bound_here(&self,cursor:Option<usize>)->bool"),
            "the append-side cursor gate is missing"
        );
        assert!(
            ep.contains("fnlast_bound_from_head(&self,head:Option<usize>)->Option<usize>")
                && ep.contains("fnfirst_bound_from_head(&self,head:Option<usize>)->Option<usize>"),
            "the refuse-and-scan anchors are missing"
        );
        for (func, gate) in [
            ("pubfnpush_send(&mutself", "letanchor=ifself.cursor_bound_here(self.send_tail){self.send_tail}else{self.last_bound_from_head(self.send_head)};"),
            ("pubfnpush_recv(&mutself", "letanchor=ifself.cursor_bound_here(self.recv_tail){self.recv_tail}else{self.last_bound_from_head(self.recv_head)};"),
            ("pubfnpush_send_front(&mutself", "letanchor=ifself.cursor_bound_here(self.send_head){self.send_head}else{self.first_bound_from_head(self.send_head)};"),
            ("pubfnpush_recv_front(&mutself", "letanchor=ifself.cursor_bound_here(self.recv_head){self.recv_head}else{self.first_bound_from_head(self.recv_head)};"),
        ] {
            let f = ep.find(func).unwrap_or_else(|| panic!("{func} gone"));
            let fb = &ep[f..(f + 2000).min(ep.len())];
            assert!(
                fb.contains(gate),
                "{func} lost its identity-gated anchor — F-SCH-REV-1-1 regressed"
            );
        }
        // notification tail append — same gated shape.
        let notif = flat(&read_anchor(NOTIF));
        assert!(
            notif.contains("fncursor_bound_here(&self,cursor:Option<usize>)->bool")
                && notif.contains("fnlast_bound_from_head(&self)->Option<usize>"),
            "notification lost the append-side gate helpers"
        );
        let pw = notif.find("fnpush_wait(&mutself").expect("push_wait gone");
        let pwb = &notif[pw..(pw + 2000).min(notif.len())];
        assert!(
            pwb.contains("letanchor=ifself.cursor_bound_here(self.tail){self.tail}else{self.last_bound_from_head()};"),
            "push_wait lost its identity-gated anchor"
        );
        // remove_from_queue's neighbour splice now consults identity
        // before each neighbour write — the second-order arm.
        let rq = ep.find("fnremove_from_queue").expect("remove_from_queue gone");
        let rq_end = ep[rq + 1..]
            .find("pubfnremove_thread")
            .map(|e| rq + 1 + e)
            .expect("remove_from_queue's end moved");
        let rqb = &ep[rq..rq_end];
        assert!(
            rqb.matches("ifentry.tcb.blocked_on==Some(BlockedOn::Endpoint(self_handle)){").count()
                >= 2,
            "remove_from_queue lost a neighbour bound consult — F-SCH-REV-1-1 regressed"
        );
        // Same second-order consult on the notification queue.
        let nrm = notif.find("pubfnremove_thread").expect("remove_thread gone");
        let nrb = &notif[nrm..(nrm + 3200).min(notif.len())];
        assert!(
            nrb.matches("ifentry.tcb.blocked_on==Some(BlockedOn::Notification(self.self_handle)){").count()
                >= 2,
            "notification remove_thread lost a neighbour bound consult"
        );
    }

    /// F-SCH-REV-1-2 — RESOLVED (sch-r1-corr): `select_max_effective`
    /// now skips foreign-bound nodes (skip-not-stop) — the selection
    /// can never hand the pop a node it must refuse, so the post-lock
    /// `return None` is a TOCTOU revalidation, not a wedge.
    #[test]
    fn rev1_f_sch_rev_1_2_pi_order_refusal_wedges() {
        let ep = flat(&read_anchor(EP));
        // Selection arms still exist — now threaded with the handle so
        // the scan can consult binding.
        assert!(
            ep.matches("letidx=Self::select_max_effective(").count() >= 2,
            "the pi-order selection arm moved"
        );
        assert!(
            ep.matches("self.self_handle)?;").count() >= 2,
            "the selection lost its self_handle — F-SCH-REV-1-2 regressed"
        );
        // The skip-not-stop arm inside the scan.
        assert!(
            ep.contains("ifdying||!bound{continue;}"),
            "select_max_effective lost the foreign-bound skip"
        );
        // The post-lock refuse arm survives as TOCTOU revalidation.
        assert!(
            ep.matches("if!bound_here{returnNone;}").count() >= 2,
            "the refuse arm moved — F-SCH-REV-1-2 re-derive"
        );
    }

    /// F-SCH-REV-1-3 — RESOLVED (sch-r1-corr): the fault-forward now
    /// installs through `commit_pending_ipc` — the shared
    /// generation+state+!timed_out gate plus `ipc_deadline` disarm —
    /// and unblocks only on a committed install.
    #[test]
    fn rev1_f_sch_rev_1_3_fault_forward_missed_disarm() {
        let intr = flat(&read_anchor(INTR));
        // The direct install shape is gone.
        assert!(
            !intr.contains("tcb.pending_ipc=Some(crate::sched::tcb::PendingIpc{"),
            "the ungated fault-forward install survives — F-SCH-REV-1-3 regressed"
        );
        // The commit-shaped path: generation rides back on the popped
        // peer, gated install, unblock only on commit.
        assert!(
            intr.contains("ep.take_last_delivered()"),
            "the fault-forward lost its popped-peer generation source"
        );
        assert!(
            intr.contains(
                "crate::sched::scheduler::commit_pending_ipc(receiver_idx,p.generation,crate::sched::tcb::ThreadState::BlockedOnReceive,crate::sched::tcb::PendingIpc{"
            ),
            "the fault-forward commit routing moved"
        );
        assert!(
            intr.contains("ifcommitted{crate::sched::scheduler::unblock_thread(receiver_idx);}"),
            "the fault-forward unblock is not commit-gated"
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
        let tb = &sched[ts..(ts + 1600).min(sched.len())];
        // Re-aim (sch-r1-corr): the consume refuses on a committed
        // install — the flag clears but the payload stands.
        assert!(
            tb.contains("ifentry.tcb.pending_ipc.is_some()||entry.tcb.reply_thread.is_some(){entry.tcb.ipc_wait_cancelled=false;returnfalse;}"),
            "the committed-state refuse arm moved — F-SCH-REV-1-4 regressed"
        );
        assert!(
            tb.contains("entry.tcb.pending_ipc=None;"),
            "the cancel consume no longer clears pending — re-derive F-SCH-REV-1-4"
        );
        // The suspend arm consults committed state before arming.
        let ss2 = sched.find("pubfnsuspend_thread").expect("suspend_thread gone");
        let sb2 = &sched[ss2..(ss2 + 4200).min(sched.len())];
        assert!(
            sb2.contains("ifentry.tcb.pending_ipc.is_none()&&entry.tcb.reply_thread.is_none(){entry.tcb.ipc_wait_cancelled=true;}"),
            "suspend arms cancel over a committed install — F-SCH-REV-1-4 regressed"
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

    /// F-SCH-REV-1-5 — RESOLVED (sch-r1-corr): the tautological
    /// `count() >= 0` disjunct is dropped; the pin binds the real bound.
    #[test]
    fn rev1_f_sch_rev_1_5_tautological_pin_arm() {
        let pins = flat(&read_anchor(AUDIT_PINS));
        assert!(
            !pins.contains("sched.matches(\"assigned_cpu:0,\").count()>=0"),
            "the tautological disjunct survives — F-SCH-REV-1-5 regressed"
        );
        assert!(
            pins.contains("sched.matches(\"assigned_cpu=0;//DefaulttoCore0\").count()>=1"),
            "the real bound on the default-core anchor moved"
        );
    }

    /// F-SCH-REV-1-6 — RESOLVED (sch-r1-corr): the purge tuple keys
    /// `(tid, object, ipc_block_seq)` — the wait-instance discriminator
    /// stamped at every bind — so a same-object re-block inside the
    /// deferral window refuses the stale purge.
    #[test]
    fn rev1_f_sch_rev_1_6_purge_keyed_on_object_not_wait_instance() {
        let sched = flat(&read_anchor(SCHED));
        assert!(
            sched.contains("purge_ipc_waiter(idx,expected,expected_seq)"),
            "the purge callsite lost the wait-instance arg"
        );
        let space = flat(&read_anchor(SPACE));
        let ps = space.find("fnpurge_ipc_waiter").expect("purge_ipc_waiter gone");
        let pb = &space[ps..(ps + 1600).min(space.len())];
        assert!(
            pb.contains("iflive!=Some((Some(expected),expected_seq)){return;}"),
            "the (binding, wait-instance) gate moved"
        );
        assert!(
            pb.contains("entry.tcb.ipc_block_seq"),
            "the purge gate lost its wait-instance consult"
        );
        // The discriminator exists on the TCB and is stamped at both
        // bind sites.
        let tcb = flat(&read_anchor(TCB));
        assert!(
            tcb.contains("pubipc_block_seq:u64,"),
            "the ipc_block_seq field moved"
        );
        let ep = flat(&read_anchor(EP));
        assert!(
            ep.contains("entry.tcb.ipc_block_seq=entry.tcb.ipc_block_seq.wrapping_add(1);") && flat(&read_anchor(NOTIF)).contains("entry.tcb.ipc_block_seq=entry.tcb.ipc_block_seq.wrapping_add(1);")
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
            .position(|l| l.starts_with("| sch-rev-1 |") )
            .expect("the sch-rev-1 ledger row is missing");
        for next_row in &rows[pos + 1..] {
            // Re-aim (sch-r1-corr): admit the `| sch` corrective lane —
            // the review's own corrective follows this row.
            assert!(
                    // Re-aim (llm-rev-1): the review lane's `| llm-`
                    // family row lands at END — admitted here.
                    // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
                    // row lands at END — admitted here.
                    // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                    next_row.starts_with("| shared-rev-1") || next_row.starts_with("| G23 |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  next_row.starts_with("| g22-r2-corr |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U36 |") /* Re-aim (g23) */ || next_row.starts_with("| vfs-rev-1") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  // Re-aim (g22-r2-corr)  // Re-aim (u36)
                    next_row.starts_with("| llm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| lo-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| u") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| contrib") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| sch") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| corr") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| arch-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| vmm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| cnode-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| tcb-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| g") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the corrective lane row lands at END.
                    || next_row.starts_with("| a-fp-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (fp-rev-1): the review lane's row lands at END.
                    || next_row.starts_with("| fp-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| shell-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (shell-rev-1) */
                    || next_row.starts_with("| evid-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective row lands at END.
                    || next_row.starts_with("| a-shell-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    || next_row.starts_with("| evid-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                    || next_row.starts_with("| a-vfs2-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || next_row.starts_with("| vfs2-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                        || next_row.starts_with("| audit-init-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                || next_row.starts_with("| a-init-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                || next_row.starts_with("| vfs3-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U30 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U33 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U31 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.

                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| U34 |") || next_row.starts_with("| G23") || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| U35 |") || next_row.starts_with("| G23") || next_row.starts_with("| rev-class-1 |") || next_row.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */, || next_row.starts_with("| G24 |") || next_row.starts_with("| G24 |") || next_row.starts_with("| G24 |") || next_row.starts_with("| G24 |") /* Re-aim (merge class-rev-1) */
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
// Re-aim (u34)
// Re-aim (u35)
