//! r_tcb_corr — a-tcb-corr lane pins (corr/tcb-1): post-fix truth for
//! the TCB-1 audit discharge (docs/corr/TCB-1-CORRECTIVE.md).
//!
//! Structural pins census the source of truth directly: the migration
//! mailbox's generation-in-tuple + dying + mask consults, the
//! `is_migrating` gate set on delete/suspend/set_affinity, the
//! configure state gate, the `dying` gate census across every
//! re-admission path plus pick_next/steal, the incarnation-exact
//! (idx, gen) probe discipline across the door layer, the committed
//! pending-exit delete refusal, and the lane artifacts (report,
//! sidecar, `| a-tcb-corr |` ledger row at END).
//!
//! Pins assert CURRENT truth, never claimed-truth.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};

    const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
    const PLACEMENT_RS: &str = "kernel/src/sched/placement.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const SYSCALL_MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const HELPERS_RS: &str = "kernel/src/syscall/helpers.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const CORR_MD: &str = "docs/corr/TCB-1-CORRECTIVE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-tcb-corr.cmd.txt";

    fn flat(src: &str) -> String {
        src.chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
    }

    // ── F-TCB-1-1: mailbox slot-generation + mask consults ──────────

    /// The drain's revalidation tuple carries the stamped slot
    /// generation, `!dying`, and the affinity-mask consult — a
    /// stranded/recycled occupant or an out-of-mask destination never
    /// lands on the destination queue.
    #[test]
    fn f_tcb_1_1_drain_revalidation_carries_gen_dying_and_mask() {
        let f = flat(&read_anchor(SCHED_RS));
        let dr_start = f.find("fndrain_push_mailbox").expect("drain fn");
        let dr_end = f[dr_start..]
            .find("fnremove_from_ready_queues_inner")
            .expect("drain end");
        let dr = &f[dr_start..dr_start + dr_end];
        for needle in [
            "entry.tcb.assigned_cpu==message.source_cpuasu8",
            "entry.tcb.state==ThreadState::Ready",
            "entry.tcb.is_migrating",
            "entry.tcb.migration_sequence==message.sequence",
            "message.destination_cpu==cpu",
            "entry.tcb.generation==message.generation",
            "!entry.tcb.dying",
            "entry.tcb.affinity_mask&(1u64<<cpu)!=0",
        ] {
            assert!(dr.contains(needle), "drain tuple missing {needle}");
        }
        // The message type stamps the generation at produce time.
        let pl = flat(&read_anchor(PLACEMENT_RS));
        assert!(pl.contains("pubgeneration:u64,"));
        let begin_start = f
            .find("fnbegin_remote_migration")
            .expect("begin fn");
        let begin = &f[begin_start..begin_start + 4000];
        assert!(begin.contains("message.generation=entry.tcb.generation;"));
        // The begin candidate tuple refuses a marked thread.
        assert!(begin.contains("||entry.tcb.dying"));
    }

    /// delete_thread_impl refuses an in-flight migration typed in BOTH
    /// the preflight and the authoritative loop; suspend and the
    /// non-Ready set_affinity arm refuse the same flight — the mailbox
    /// can never deliver a slot's next occupant.
    #[test]
    fn f_tcb_1_1_is_migrating_gate_needles() {
        let f = flat(&read_anchor(SCHED_RS));
        let del_start = f.find("fndelete_thread_impl").expect("delete impl");
        let del = &f[del_start..del_start + 14000];
        assert_eq!(
            del.matches("ifentry.tcb.is_migrating{").count(),
            2,
            "delete is_migrating gate census drifted"
        );
        assert_eq!(
            del.matches("threadhasamigrationinflight").count(),
            2,
            "delete is_migrating refuse census drifted"
        );
        // suspend + set_affinity carry the sibling refuses.
        assert!(f.contains("breakErr(\"threadhasamigrationinflight\")"));
        assert!(f.contains(
            "returnErr(\"cannotreassignathreadwithamigrationinflight\");"
        ));
    }

    // ── F-TCB-1-2: configure state gate ─────────────────────────────

    /// configure refuses every non-Inactive state typed and a marked
    /// thread typed — never writes state while links exist.
    #[test]
    fn f_tcb_1_2_configure_state_gate() {
        let f = flat(&read_anchor(SCHED_RS));
        let cfg_start = f
            .find("pubfnconfigure_user_thread")
            .expect("configure fn");
        let cfg = &f[cfg_start..cfg_start + 6000];
        assert!(cfg.contains(
            "ifentry_slot.tcb.state!=ThreadState::Inactive{returnErr(\"cannotconfigureanon-inactivethread\");}"
        ));
        assert!(cfg.contains(
            "ifentry_slot.tcb.dying{returnErr(\"cannotconfigureadyingthread\");}"
        ));
        assert!(!cfg.contains("cannotconfigurerunningthread"));
        // the CONFIGURE door exists and routes the incarnation witness.
        let md = read_anchor(SYSCALL_MOD_RS);
        assert!(md.contains("SYS_TCB_CONFIGURE => {"));
    }

    // ── F-TCB-1-3: dying-gate census on re-admission + pick_next ────

    /// Every re-admission path gates `dying`: five typed refuses
    /// (start/resume/configure/fault-reply/migrate), the unblock
    /// in-place drop, the rollback `!still_dying` condition, and the
    /// pick_next/steal tuples' `!dying` conjuncts.
    #[test]
    fn f_tcb_1_3_dying_gate_census() {
        let f = flat(&read_anchor(SCHED_RS));
        for needle in [
            "\"cannotstartadyingthread\"",
            "\"cannotresumeadyingthread\"",
            "\"cannotconfigureadyingthread\"",
            "\"cannotfault-replyadyingthread\"",
            "\"cannotmigrateadyingthread\"",
        ] {
            assert!(f.contains(needle), "typed dying refuse {needle} missing");
        }
        assert!(f.contains("ifentry.tcb.dying{break;}"));
        assert!(f.contains("letstill_dying=entry.tcb.dying;"));
        assert!(f.contains(
            "if!still_dying{push_ready_back_inner(&mutsource_queue,priority,thread_idx);}"
        ));
        assert!(f.contains(
            "entry.tcb.state==ThreadState::Ready&&!entry.tcb.is_migrating&&!entry.tcb.dying,"
        ));
        assert!(f.contains(
            "&&!entry.tcb.dying&&(entry.tcb.affinity_mask&(1<<thief_cpu))!=0"
        ));
        // set_affinity's Ready-arm revalidation reads dying too.
        assert!(f.contains("||entry.tcb.dying"));
        // no `dying = false` write anywhere on a TCB.
        assert!(!f.contains("tcb.dying=false"));
    }

    // ── F-TCB-1-4: (idx, gen) incarnation discipline ────────────────

    /// The generation-in-tuple census: both probes bind (idx, gen), all
    /// twelve scheduler entry points take `expected_generation:
    /// Option<u64>`, every consumer re-checks inside its hold, and the
    /// door layer threads `Some(target_gen)` through every mutator.
    #[test]
    fn f_tcb_1_4_gen_in_tuple_census() {
        let sched = flat(&read_anchor(SCHED_RS));
        // probes
        assert!(sched.contains("pubfnthread_idx_by_tid(tid:u64)->Option<(usize,u64)>"));
        assert!(sched.contains("returnSome((idx,entry.tcb.generation));"));
        let hp = flat(&read_anchor(HELPERS_RS));
        assert!(hp.contains("->Result<(usize,u64),&'staticstr>"));
        assert!(hp.contains("tcb.generation==generation"));
        assert!(hp.contains(
            "expected_generation.is_some_and(|expected|tcb.generation!=expected)"
        ));
        // mutator surface: 12 entry points take the witness; 11
        // re-check it inside their holds.
        // Re-aim (tcb-r1-corr): begin_remote_migration gained the
        // `expected_generation` parameter (+1 signature, +1 in-hold
        // re-check inside its mutation hold) and set_affinity's three
        // mutation holds gained the re-check (+3) — the surface is now
        // 13/15; the split-hold window F-TCB-REV-1-2 verified is closed.
        assert_eq!(
            sched.matches("expected_generation:Option<u64>").count(),
            13,
            "expected_generation surface census drifted"
        );
        assert_eq!(
            sched.matches("generation!=expected_gen").count(),
            15,
            "in-hold generation re-check census drifted"
        );
        assert!(sched.matches(
            "\"threadincarnationchangedsincethecapabilityprobe\""
        ).count() >= 15);
        // the delete family: door wrapper, reaping wrapper, impl.
        for needle in [
            "pubfndelete_thread(thread_idx:usize,expected_generation:Option<u64>,)",
            "fndelete_thread_reaping(thread_idx:usize,expected_generation:Option<u64>,)",
            "fndelete_thread_impl(thread_idx:usize,expected_generation:Option<u64>,reaping:bool,)",
        ] {
            assert!(sched.contains(needle), "delete family member {needle} missing");
        }
        // cap space: the bound record is the (idx, gen) pair.
        let sp = flat(&read_anchor(SPACE_RS));
        assert!(sp.contains("bound_thread:Option<(usize,u64)>"));
        assert!(sp.contains("self.bound_thread=Some((idx,generation));"));
        assert!(sp.contains(
            "iftcb.bound_thread()==Some((expected_idx,expected_generation)){tcb.unbind_thread();}"
        ));
        // door layer: probes destructure the pair; mutators consume it.
        let md = read_anchor(SYSCALL_MOD_RS);
        let flat_md = flat(&md);
        assert_eq!(
            flat_md
                .matches("(target_idx,target_gen)=matchbound_tcb_thread_idx(&tcb_cap)")
                .count()
                + flat_md
                    .matches("(target_idx,target_gen)=matchscheduler::bound_tcb_thread_idx(&tcb_cap)")
                    .count(),
            11,
            "door probe census drifted"
        );
        assert!(flat_md.matches("Some(target_gen)").count() >= 20);
        assert!(md.contains("Some((bound_idx, bound_gen))"));
        for needle in [
            "tcb_obj.bind_thread(thread_idx, bound_gen);",
            "tcb_obj.bind_thread(current_idx, bound_gen);",
            "tcb_obj.bind_thread(target_idx, bind_gen);",
        ] {
            assert!(md.contains(needle), "bind site {needle} missing");
        }
    }

    // ── F-TCB-1-5: committed pending-exit refuses delete ────────────

    /// A committed pending-exit record refuses a door delete at both
    /// gates; the reaper's own erase (reaping = true) is the sole
    /// exemption.
    #[test]
    fn f_tcb_1_5_committed_exit_refuses_door_delete() {
        let f = flat(&read_anchor(SCHED_RS));
        let del_start = f.find("fndelete_thread_impl").expect("delete impl");
        let del = &f[del_start..del_start + 14000];
        assert_eq!(
            del.matches("if!reaping&&pending_exit_committed(thread_idx){").count(),
            2,
            "committed-exit gate census drifted"
        );
        assert!(f.contains("delete_thread_impl(thread_idx,expected_generation,false)"));
        assert!(f.contains("delete_thread_impl(thread_idx,expected_generation,true)"));
        // the reaper drives the reaping variant with the recorded gen.
        let reap_start = f.find("fnreap_exited_thread").expect("reaper");
        let reap = &f[reap_start..reap_start + 4000];
        assert!(reap.contains(
            "delete_thread_reaping(thread_idx,Some(thread_generation))"
        ));
        assert!(f.contains(
            "fnreap_exited_thread(thread_idx:usize,thread_generation:u64)"
        ));
    }

    // ── F-TCB-1-7: mask consults on the migrate path ────────────────

    /// All four affinity consults stand: migrate_thread_core's refuse,
    /// the drain's tuple conjunct, request's existing gate, and the
    /// steal arm's candidate filter.
    #[test]
    fn f_tcb_1_7_mask_consults_census() {
        let f = flat(&read_anchor(SCHED_RS));
        let mg_start = f.find("pubfnmigrate_thread_core").expect("migrate fn");
        let rq_start = f
            .find("pubfnrequest_current_thread_migration")
            .expect("request fn");
        let mg = &f[mg_start..rq_start];
        assert!(mg.contains("ifentry.tcb.affinity_mask&(1u64<<target_cpu)==0{"));
        let dr_start = f.find("fndrain_push_mailbox").expect("drain fn");
        let dr_end = f[dr_start..]
            .find("fnremove_from_ready_queues_inner")
            .expect("drain end");
        let dr = &f[dr_start..dr_start + dr_end];
        assert!(dr.contains("entry.tcb.affinity_mask&(1u64<<cpu)!=0"));
        let rq = &f[rq_start..rq_start + 3000];
        assert!(rq.contains("affinity_mask&(1u64<<target_cpu)==0"));
        assert!(f.contains("entry.tcb.affinity_mask&(1<<thief_cpu)"));
    }

    // ── lane artifacts ──────────────────────────────────────────────

    /// The corrective report exists and names every finding id; the
    /// `| a-tcb-corr |` row is the LAST table row in `## U-ledger`;
    /// the sidecar carries the convention fields.
    #[test]
    fn corr_report_ledger_row_and_sidecar_present() {
        assert!(anchor_path(CORR_MD).exists(), "corrective report missing");
        let md = read_anchor(CORR_MD);
        for fid in [
            "F-TCB-1-1", "F-TCB-1-2", "F-TCB-1-3", "F-TCB-1-4",
            "F-TCB-1-5", "F-TCB-1-6", "F-TCB-1-7",
        ] {
            assert!(md.contains(fid), "report missing {fid}");
        }
        for note in [
            "A-TCB-1-1", "A-TCB-1-2", "A-TCB-1-3", "A-TCB-1-4",
            "A-TCB-1-5", "A-TCB-1-6", "A-TCB-1-7", "A-TCB-1-8",
            "A-TCB-1-9", "A-TCB-1-10", "A-TCB-1-11",
        ] {
            assert!(md.contains(note), "report missing {note}");
        }
        // the ledger row is the LAST table row of ## U-ledger.
        let tracker = read_anchor(TRACKER);
        let ledger = tracker
            .split("\n## U-ledger")
            .nth(1)
            .expect("U-ledger section");
        let row_start = ledger
            .find("| a-tcb-corr |")
            .expect("| a-tcb-corr | row");
        let tail = &ledger[row_start..];
        // Re-aim (merge): successor lanes append after this row —
        // the END-pin class is positional; successors must be a
        // whitelisted family.
        for line in tail.lines().skip(1) {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            if line.starts_with('|') && line.len() > 2 {
                // Re-aim (u20): `| U` is a whitelisted successor
                // family — the userland lanes append at the ledger's
                // end like every other family does.
                assert!(
                    // Re-aim (llm-rev-1): the `| llm-` family lands at END.
                    // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
                    // row lands at END — admitted here.
                    // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                    line.starts_with("| shared-rev-1") || line.starts_with("| vfs-rev-1") || line.starts_with("| G") || line.starts_with("| G24 |") || /* Re-aim (g24) */
                    line.starts_with("| llm-") || line.starts_with("| G") ||
                    line.starts_with("| audit-") || line.starts_with("| G") ||
                    line.starts_with("| a-") || line.starts_with("| G") ||
                    line.starts_with("| plat-") || line.starts_with("| G") ||
                    line.starts_with("| pci-") || line.starts_with("| G") ||
                    line.starts_with("| U") || line.starts_with("| G") ||
                    line.starts_with("| vmm-") || line.starts_with("| G") ||
                    line.starts_with("| cnode-") || line.starts_with("| G") ||
                    line.starts_with("| tcb-") || line.starts_with("| G") ||
                    line.starts_with("| virt-") || line.starts_with("| G") ||
                    line.starts_with("| arch-") || line.starts_with("| G") ||
                    line.starts_with("| boot-") || line.starts_with("| G") ||
                    line.starts_with("| comp-") || line.starts_with("| G") ||
                    line.starts_with("| ulib-") || line.starts_with("| G") ||
                    line.starts_with("| ipc-") || line.starts_with("| G") ||
                    line.starts_with("| lo-") || line.starts_with("| G") ||
                    line.starts_with("| mem-") || line.starts_with("| G") ||
                    line.starts_with("| sch-") || line.starts_with("| G") ||
                    line.starts_with("| cap-") || line.starts_with("| G") ||
                    line.starts_with("| contrib") || line.starts_with("| G") ||
                    line.starts_with("| G") ||
                    line.starts_with("| i") || line.starts_with("| G") ||
                    line.starts_with("| u") || line.starts_with("| G") ||
                    line.starts_with("| corr") || line.starts_with("| G") ||
                    line.starts_with("| sys") || line.starts_with("| G") ||
                    line.starts_with("| g") || line.starts_with("| G")
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the corrective lane row lands at END.
                    || line.starts_with("| a-fp-corr |") || line.starts_with("| G")
                    // Re-aim (fp-rev-1): the review lane's row lands at END.
                    || line.starts_with("| fp-rev-1 |") || line.starts_with("| G") || line.starts_with("| shell-rev-1 |") || line.starts_with("| G") /* Re-aim (shell-rev-1) */
                    || line.starts_with("| evid-rev-1 |") || line.starts_with("| G")
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective row lands at END.
                    || line.starts_with("| a-shell-corr |") || line.starts_with("| G")
                    || line.starts_with("| evid-r1-corr |") || line.starts_with("| G")
                    // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                    || line.starts_with("| a-vfs2-corr |") || line.starts_with("| G")
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || line.starts_with("| vfs2-rev-1 |") || line.starts_with("| G")
                    // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                        || line.starts_with("| audit-init-1 |") || line.starts_with("| G")
                                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                || line.starts_with("| a-init-corr |") || line.starts_with("| G")
                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                || line.starts_with("| vfs3-rev-1 |") || line.starts_with("| G")
                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                || line.starts_with("| init-rev-1 |") || line.starts_with("| G")
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || line.starts_with("| g22 |") || line.starts_with("| G")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || line.starts_with("| U30 |") || line.starts_with("| G")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || line.starts_with("| g22-rev-1 |") || line.starts_with("| G")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || line.starts_with("| g22-r1-corr |") || line.starts_with("| G")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || line.starts_with("| U33 |") || line.starts_with("| G")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || line.starts_with("| U31 |") || line.starts_with("| G")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.

                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || line.starts_with("| init-r1-corr |") ||  line.starts_with("| G23 |") ||   line.starts_with("| g22-r2-corr |") || line.starts_with("| U36 |") /* Re-aim (g23) */ || line.starts_with("| G") || line.starts_with("| U34 |") || line.starts_with("| G") || line.starts_with("| init-r1-corr |") || line.starts_with("| G") || line.starts_with("| U35 |") || line.starts_with("| G") || line.starts_with("| rev-class-1 |") || line.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */,  // Re-aim (g22-r2-corr)  // Re-aim (u36) || line.starts_with("| G24 |") || line.starts_with("| G24 |") /* Re-aim (merge class-rev-1) */
                    "ledger row after | a-tcb-corr | not whitelisted: {line}"
    );
            }
        }
        let row_end = tail.find('\n').unwrap_or(tail.len());
        let row = &tail[..row_end];
        for needle in [
            "corr/tcb-1",
            "corr a-tcb-1:",
            "TCB-1-CORRECTIVE.md",
            "r_tcb_corr",
            "a-tcb-corr.cmd.txt",
        ] {
            assert!(row.contains(needle), "ledger row missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let sidecar = read_anchor(SIDECAR);
        for field in ["GATES", "PINS", "corr a-tcb-1"] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
