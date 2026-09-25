//! r_tcb_r1_corr — tcb-r1-corr lane pins (corr/tcb-r1): post-fix truth for
//! the REV-TCB-1 discharge (docs/reviews/REV-TCB-1.md →
//! docs/corr/TCB-R1-CORRECTIVE.md).
//!
//! Structural pins census the source of truth directly: the demote arm's
//! `dying` consult (a marked current parks `Inactive` — the reaper's
//! collectable shape — and never re-enters Ready), the closed
//! re-admission census over every `→Ready` write / `push` / `enqueue` /
//! `demote` site (each gated or provably-inert documented), the
//! `expected_generation` re-checks hoisted into the mutation holds
//! (`begin_remote_migration` carries the parameter; set_affinity's three
//! mutation holds re-check it; the demote-path and steal callers pass
//! the generation they observed), the note dispositions (ungated
//! unblock-shape arms documented provably inert; the bare-`None`
//! teardown residual dispositioned; "14 held guards" corrected — the
//! held-guard count is 15 on this tree), the re-pinned 8/6/0 `dying`
//! write census, and the lane artifacts (corrective report, sidecar,
//! `| tcb-r1-corr |` ledger row at END).
//!
//! Pins assert CURRENT truth, never claimed-truth.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};

    const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
    const PLACEMENT_RS: &str = "kernel/src/sched/placement.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const SYSCALL_MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const FASTPATH_RS: &str = "kernel/src/arch/x86_64/syscall.rs";
    const CONSUMER_RS: &str = "kernel/src/component/consumer.rs";
    const TCB_RS: &str = "kernel/src/sched/tcb.rs";
    const SCHED_MOD_RS: &str = "kernel/src/sched/mod.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const CORR_MD: &str = "docs/corr/TCB-R1-CORRECTIVE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/tcb-r1-corr.cmd.txt";
    const UNSAFE_INV: &str = "docs/ring0/UNSAFE_INVENTORY.md";
    const COMP_INV: &str = "docs/ring0/RING0_COMPONENT_INVENTORY.md";
    const INVARIANTS: &str = "docs/ring0/KERNEL_INVARIANTS.md";

    fn flat(src: &str) -> String {
        src.chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
    }

    // ── F-TCB-REV-1-1: demote-arm dying consult ─────────────────────

    /// The demote arm consults `dying` BEFORE the Running → Ready
    /// re-queue: a marked current is parked `Inactive` — the exact
    /// state the reaper's `dying && Inactive` probe collects — and
    /// `state_is_running` stays false so neither the same-cpu push nor
    /// the migration handoff runs for it. The non-marked path keeps
    /// the demote + replenish + `pending_migration_target` handoff +
    /// `assigned_cpu`/`active_on_cpu` fix-up + push verbatim.
    #[test]
    fn f_tcb_rev_1_1_demote_arm_dying_gate() {
        let f = flat(&read_anchor(SCHED_RS));
        let rs_start = f
            .find("fnreschedule_current_inner(q:&mutCoreQueue,cpu:usize)->Option<PendingSwitch>")
            .expect("reschedule_current_inner fn");
        let rs_end = f[rs_start..]
            .find("drain_push_mailbox(q,cpu);")
            .expect("demote drain");
        let arm = &f[rs_start..rs_start + rs_end];
        // The gated arm: Running-branch if → (lane comment) → dying
        // consult → Inactive park | else demote verbatim.
        let running_if = arm
            .find("ifentry.tcb.state==ThreadState::Running{")
            .expect("demote arm Running branch");
        let gate_rel = arm[running_if..]
            .find(
                "ifentry.tcb.dying{entry.tcb.state=ThreadState::Inactive;}else{state_is_running=true;entry.tcb.state=ThreadState::Ready;entry.sched_ctx.replenish(q.local_ticks);"
            )
            .expect("dying gate before the re-queue");
        // The lane marker comment sits between the two ifs.
        assert!(arm[running_if..running_if + gate_rel]
            .contains("a-tcb-r1-corr(F-TCB-REV-1-1)"));
        // The parked path produces the reaper's collectable shape and
        // no Ready write, no replenish, no push for the marked thread.
        assert!(arm.contains("entry.tcb.pending_migration_target.take()"));
        // The migration handoff still passes the observed incarnation
        // into the mutation hold (F-TCB-REV-1-2 plumbing).
        assert!(f.contains("incumbent_gen=entry.tcb.generation;"));
        assert!(f.contains(
            "begin_remote_migration(cur_idx,cpu,assignedasusize,Some(incumbent_gen),)"
        ));
        // The reaper's probe still requires `dying && Inactive` — the
        // demote target is that collectable shape, not a third limbo.
        assert!(f.contains(
            "Some(entry)ifentry.tcb.dying&&entry.tcb.state==ThreadState::Inactive=>"
        ));
        // `block_current`'s `s == state` arm admits the already-Inactive
        // marked thread — the no-IRQ path parks identically (backstop).
        assert!(f.contains("||s==state{entry.tcb.state=state;state_is_blocked=true;"));
    }

    /// The wedge's terminal composition is closed end-to-end: pick
    /// excludes `dying`, the door delete still refuses a committed
    /// pending exit (non-reaper), and the SYS_PROCESS_EXIT ordering
    /// (mark+commit → serial → block_current) is unchanged.
    #[test]
    fn f_tcb_rev_1_1_wedge_composition_closed() {
        let f = flat(&read_anchor(SCHED_RS));
        assert!(f.contains(
            "entry.tcb.state==ThreadState::Ready&&!entry.tcb.is_migrating&&!entry.tcb.dying,"
        ));
        assert_eq!(
            f.matches("if!reaping&&pending_exit_committed(thread_idx){")
                .count(),
            2,
            "committed-exit gate census drifted"
        );
        let md = flat(&read_anchor(SYSCALL_MOD_RS));
        let exit_start = md.find("SYS_PROCESS_EXIT=>{").expect("exit door");
        let exit_len = md[exit_start..]
            .find("SYS_TCB_DELETE=>{")
            .expect("delete door follows exit");
        let exit = &md[exit_start..exit_start + exit_len];
        let mark = exit
            .find("mark_dying_commit_pending_exit(self_idx);")
            .expect("mark call");
        let block = exit
            .find("block_current(ThreadState::Inactive)")
            .expect("block_current call");
        assert!(mark < block, "mark must precede block_current");
        // The corrective's committed mark still exists — the demote
        // consult makes its mid-window demotion collectable.
        assert!(f.contains("fnmark_dying_commit_pending_exit(thread_idx:usize){"));
    }

    // ── census-complete: every →Ready / queue-push site ────────────

    /// The re-admission census is closed: every site that writes
    /// `ThreadState::Ready` or pushes/enqueues a ready node is either
    /// gated on `dying` or documented provably inert (the corrective
    /// doc's census table, asserted verbatim here).
    ///
    /// scheduler.rs `entry.tcb.state = ThreadState::Ready` = 8 sites:
    /// demote-else (gated by this lane), IPC sweep (inert), unblock
    /// (gated :2887), resume (gated), start (gated), fault_reply ×3
    /// (gated); plus `tcb.state` fresh-TCB init at create_user_thread.
    #[test]
    fn readmission_census_complete() {
        let f = flat(&read_anchor(SCHED_RS));
        assert_eq!(
            f.matches("entry.tcb.state=ThreadState::Ready;").count(),
            8,
            "Ready-write census drifted"
        );
        // — gated sites: a `dying` consult stands in the same hold/arm.
        for needle in [
            // demote arm (this lane)
            "ifentry.tcb.dying{entry.tcb.state=ThreadState::Inactive;}",
            // unblock_thread: wake dropped in place, never re-queued
            "ifentry.tcb.dying{break;}",
            // typed refuses: resume / start / fault_reply / migrate / configure
            "\"cannotresumeadyingthread\"",
            "\"cannotstartadyingthread\"",
            "\"cannotfault-replyadyingthread\"",
            "\"cannotmigrateadyingthread\"",
            "\"cannotconfigureadyingthread\"",
            // rollback_timed_out: the captured consult skips the re-push
            "letstill_dying=entry.tcb.dying;",
            "if!still_dying{push_ready_back_inner(&mutsource_queue,priority,thread_idx);}",
            // drain tuple: `!dying` + stamped gen + mask legs
            "!entry.tcb.dying&&entry.tcb.affinity_mask&(1u64<<cpu)!=0",
            // steal candidate filter + incarnation capture
            "&&!entry.tcb.dying&&(entry.tcb.affinity_mask&(1<<thief_cpu))!=0",
            "candidate_gen=entry.tcb.generation;",
            // begin's candidate tuple refuses a marked thread outright
            "||entry.tcb.active_on_cpu.is_some()||entry.tcb.dying{returnErr(\"threadisnotasource-readymigrationcandidate\");}",
            // set_affinity Ready-arm compound revalidation reads dying
            "||entry.tcb.is_migrating||entry.tcb.dying{returnErr(\"threadstatechangedduringaffinitymigration\");}",
        ] {
            assert!(f.contains(needle), "gated site missing {needle}");
        }
        // — justified-inert sites keep the reviewed shape:
        //   IPC-timeout sweep arm (documented provably inert — see
        //   F-TCB-REV-1-3 disposition; the `dying && BlockedOn*` shape
        //   exists only inside a delete's transient mark→gate window
        //   that either erases the occupant or restores `was_dying`,
        //   and a refused mark leaves a live waiter whose legitimate
        //   timeout must still wake it).
        assert!(f.contains(
            "ThreadState::BlockedOnSend|ThreadState::BlockedOnReceiveifentry.tcb.ipc_deadline==evt_deadline&&entry.tcb.ipc_wait_seq==evt_wait_seq=>{"
        ));
        //   fresh-TCB init: create_user_thread / configure_kernel /
        //   configure_user stamp Ready on a TCB whose `dying` is false
        //   by construction.
        assert!(f.contains("tcb.state=ThreadState::Ready;//CRITICAL"));
        let tcb = flat(&read_anchor(TCB_RS));
        assert_eq!(
            tcb.matches("self.state=ThreadState::Ready;").count(),
            2,
            "configure_* fresh-TCB init drifted"
        );
        //   sched/mod.rs Ready stamps are cfg(test) fixtures only.
        let sm = flat(&read_anchor(SCHED_MOD_RS));
        assert!(sm.contains("tcb.state=ThreadState::Ready;"));
        //   fastpath reply legs — two peer Ready transitions,
        //   documented provably inert (same transient-window proof as
        //   the sweep; see corr doc).
        let fp = flat(&read_anchor(FASTPATH_RS));
        assert_eq!(
            fp.matches("tcb.state=ThreadState::Ready;").count(),
            2,
            "fastpath reply-leg census drifted"
        );
        // — non-admissions: set_thread_priority re-push is a re-order
        //   of an already-Ready node under hold; suspend's Ready arm
        //   removes, never pushes; request_current_thread_migration
        //   writes only `pending_migration_target` (the demote consumes
        //   it on the next gated handoff).
        let rq_start = f
            .find("pubfnrequest_current_thread_migration(")
            .expect("request fn");
        let rq_end = f[rq_start..]
            .find("pubfnconfigure_user_thread")
            .expect("configure fn follows request");
        let rq = &f[rq_start..rq_start + rq_end];
        assert!(!rq.contains("state=ThreadState::Ready"));
        assert!(rq.contains("entry.tcb.pending_migration_target=Some(target_cpuasu8);"));
    }

    // ── F-TCB-REV-1-2: gen re-checks inside the mutation holds ──────

    /// `begin_remote_migration` carries `expected_generation` and its
    /// THREADS hold re-checks the incarnation BEFORE the candidate
    /// tuple — every caller forwards what it probed or observed:
    /// migrate/set_affinity `expected_generation`, demote-path
    /// `Some(incumbent_gen)`, steal `Some(stolen_gen)`.
    #[test]
    fn f_tcb_rev_1_2_gen_rechecks_in_mutation_holds() {
        let f = flat(&read_anchor(SCHED_RS));
        assert!(f.contains(
            "fnbegin_remote_migration(thread_idx:usize,source_cpu:usize,target_cpu:usize,expected_generation:Option<u64>,)->Result<placement::MigrationMessage,&'staticstr>{"
        ));
        // The recheck precedes the candidate tuple inside the same hold.
        let b_start = f
            .find("fnbegin_remote_migration(")
            .expect("begin fn");
        let b_end = f[b_start..]
            .find("fnrollback_remote_migration")
            .expect("rollback fn");
        let b = &f[b_start..b_start + b_end];
        let lock = b
            .find("letmutthread=THREADS[thread_idx].lock();")
            .expect("begin hold");
        let recheck = b
            .find(
                "ifletSome(expected_gen)=expected_generation{ifentry.tcb.generation!=expected_gen{returnErr(\"threadincarnationchangedsincethecapabilityprobe\");}"
            )
            .expect("begin gen recheck");
        let tuple = b
            .find("entry.tcb.assigned_cpuasusize!=source_cpu")
            .expect("begin candidate tuple");
        assert!(lock < recheck && recheck < tuple, "begin hold order drifted");
        assert!(b.contains("message.generation=entry.tcb.generation;"));
        // All four call sites forward an incarnation witness.
        for needle in [
            "begin_remote_migration(cur_idx,cpu,assignedasusize,Some(incumbent_gen),)",
            "begin_remote_migration(thread_idx,current_cpu,valid_cpu,expected_generation,)",
            "begin_remote_migration(thread_idx,source_cpu,target_cpu,expected_generation)",
            "begin_remote_migration(idx,my_cpu,thief_cpu,Some(stolen_gen),)",
        ] {
            assert!(f.contains(needle), "begin caller {needle} drifted");
        }
        // set_affinity: four `expected_gen` consults — probe hold plus
        // all three mutation holds (Ready-migrate arm, direct-write
        // arm, same-CPU arm).
        let sa_start = f
            .find("pubfnset_affinity(thread_idx:usize,affinity_mask:u64,expected_generation:Option<u64>,)")
            .expect("set_affinity fn");
        let sa_end = f[sa_start..]
            .find("pubfnmigrate_thread_core")
            .expect("migrate fn follows set_affinity");
        let sa = &f[sa_start..sa_start + sa_end];
        assert_eq!(
            sa.matches("ifletSome(expected_gen)=expected_generation").count(),
            4,
            "set_affinity held-guard census drifted"
        );
    }

    /// The `(idx, gen)` surface re-derived: 13 `expected_generation`
    /// signatures (12 mutators + begin_remote_migration), 15 in-hold
    /// `generation != expected_gen` re-checks (11 + begin + 3
    /// set_affinity mutation holds), ≥15 typed incarnation refuses,
    /// 11 door probes — the doc's corrected "held guards" count.
    #[test]
    fn gen_surface_census_13_15() {
        let sched = flat(&read_anchor(SCHED_RS));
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
        assert!(
            sched
                .matches("\"threadincarnationchangedsincethecapabilityprobe\"")
                .count()
                >= 15
        );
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
        let pl = flat(&read_anchor(PLACEMENT_RS));
        assert!(pl.contains("pubgeneration:u64,"));
    }

    // ── F-TCB-REV-1-3/-1-4: note dispositions ───────────────────────

    /// The ungated unblock-shape arms are dispositioned provably
    /// inert (their reviewed shape is preserved — the gate class is
    /// closed by the write census, not by a new consult that would
    /// strand a live waiter), and `teardown_booted_component`'s
    /// bare-`None` delete is dispositioned safe-by-construction —
    /// both recorded in the corrective doc's note table.
    #[test]
    fn f_tcb_rev_1_3_note_dispositions() {
        let f = flat(&read_anchor(SCHED_RS));
        // IPC-timeout sweep arm — shape preserved, documented inert.
        let sweep_start = f.find("fndrain_expired_timer_events").expect("sweep fn");
        let sweep = &f[sweep_start..sweep_start + 9000];
        let ready = sweep
            .find("entry.tcb.state=ThreadState::Ready;")
            .expect("sweep Ready write");
        assert!(
            !sweep[..ready].contains(".dying"),
            "sweep gained a dying consult — disposition drifted"
        );
        // fastpath reply legs — shape preserved, documented inert.
        let fp = flat(&read_anchor(FASTPATH_RS));
        let c_start = fp
            .find("client_entry.tcb.state=ThreadState::Ready;")
            .expect("client reply leg");
        assert!(
            !fp[..c_start].contains("client_entry.tcb.dying"),
            "client reply leg gained a dying consult — disposition drifted"
        );
        // teardown_booted_component keeps the bare-`None` call — the
        // corr doc names it safe-by-construction (single-actor
        // spawn-unwind; the delete's own typed refusals still apply).
        let cc = flat(&read_anchor(CONSUMER_RS));
        assert!(cc.contains("scheduler::delete_thread(booted.thread_idx,None);"));
        let md = read_anchor(CORR_MD);
        for needle in ["teardown_booted_component", "bare-`None`", "inert"] {
            assert!(md.contains(needle), "corr doc missing {needle}");
        }
    }

    /// The `dying` write census re-pinned at equal strength (the
    /// review's unpinned-prose note): 2 `= true` writes (delete mark +
    /// commit mark) + 6 conditional restores (`was_dying ||
    /// pending_exit_committed`) = 8 total; 0 `= false` writes on TCBs
    /// (the 4 space.rs hits are `vcpu.latch`, a different object).
    #[test]
    fn dying_write_census_8_6_0() {
        let f = flat(&read_anchor(SCHED_RS));
        assert_eq!(
            f.matches("entry.tcb.dying=true;").count(),
            2,
            "dying=true write census drifted"
        );
        assert_eq!(
            f.matches("entry.tcb.dying=was_dying||pending_exit_committed(thread_idx);")
                .count(),
            6,
            "conditional-restore census drifted"
        );
        assert!(!f.contains("tcb.dying=false"), "a dying=false TCB write appeared");
        let sp = flat(&read_anchor(SPACE_RS));
        assert!(!sp.contains("entry.tcb.dying=false"));
        assert!(sp.matches("latch.lock().dying=false").count() >= 4);
    }

    // ── lane artifacts ──────────────────────────────────────────────

    /// The corrective report exists and names every review finding id;
    /// the `| tcb-r1-corr |` row is the LAST table row in `## U-ledger`
    /// (successor rows must be a whitelisted family); the sidecar
    /// carries the convention fields.
    #[test]
    fn corr_report_ledger_row_and_sidecar_present() {
        assert!(anchor_path(CORR_MD).exists(), "corrective report missing");
        let md = read_anchor(CORR_MD);
        for fid in [
            "F-TCB-REV-1-1",
            "F-TCB-REV-1-2",
            "F-TCB-REV-1-3",
            "F-TCB-REV-1-4",
        ] {
            assert!(md.contains(fid), "report missing {fid}");
        }
        for needle in [
            "re-admission census",
            "demote",
            // lane-cut truth: the report cites its own 145,914;
            // merged truth 145,933 lives in the doc tails/pins.
            "145,914",
            "tcb-r1-corr.cmd.txt",
        ] {
            assert!(md.contains(needle), "report missing {needle}");
        }
        // the ledger row is the LAST table row of ## U-ledger;
        // successors are positional-whitelisted families.
        let tracker = read_anchor(TRACKER);
        let ledger = tracker
            .split("\n## U-ledger")
            .nth(1)
            .expect("U-ledger section");
        let row_start = ledger
            .find("| tcb-r1-corr |")
            .expect("| tcb-r1-corr | row");
        let tail = &ledger[row_start..];
        for line in tail.lines().skip(1) {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            if line.starts_with('|') && line.len() > 2 {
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
                    line.starts_with("| tcb-") || line.starts_with("| G") ||
                    line.starts_with("| cnode-") || line.starts_with("| G") ||
                    line.starts_with("| vmm-") || line.starts_with("| G") ||
                    line.starts_with("| U") || line.starts_with("| G") ||
                    line.starts_with("| sys") || line.starts_with("| G") ||
                    line.starts_with("| virt-") || line.starts_with("| G") ||
                    line.starts_with("| arch-") || line.starts_with("| G") ||
                    line.starts_with("| boot-") || line.starts_with("| G") ||
                    line.starts_with("| comp-") || line.starts_with("| G") ||
                    line.starts_with("| ulib-") || line.starts_with("| G") ||
                    line.starts_with("| u") || line.starts_with("| G") ||
                    line.starts_with("| ipc-") || line.starts_with("| G") ||
                    line.starts_with("| lo-") || line.starts_with("| G") ||
                    line.starts_with("| mem-") || line.starts_with("| G") ||
                    line.starts_with("| sch-") || line.starts_with("| G") ||
                    line.starts_with("| cap-") || line.starts_with("| G") ||
                    line.starts_with("| contrib") || line.starts_with("| G") ||
                    line.starts_with("| G") ||
                    line.starts_with("| iommu-") || line.starts_with("| G") ||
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
                    "ledger row after | tcb-r1-corr | not whitelisted: {line}"
    );
            }
        }
        let row_end = tail.find('\n').unwrap_or(tail.len());
        let row = &tail[..row_end];
        for needle in [
            "corr/tcb-r1",
            "corr tcb-r1-corr:",
            "TCB-R1-CORRECTIVE.md",
            "r_tcb_r1_corr",
            "tcb-r1-corr.cmd.txt",
        ] {
            assert!(row.contains(needle), "ledger row missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP",
            "RUNNER",
            "BASE",
            "BRANCH",
            "COMMITS",
            "SCOPE",
            "PINS",
            "METHOD",
            "GATES",
            "corr tcb-r1-corr",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }

    /// Mechanical recount pinned at merged truth: 248 .rs /
    /// 145,933 LoC / 564 lexical unsafe / 133 `asm!` — and the three
    /// inventory doc tails carry the tcb-r1-corr recount row.
    #[test]
    fn mechanical_recount_cells() {
        let md = read_anchor(CORR_MD);
        // report = lane-cut truth (145,914); merged truth 145,933 is
        // asserted on the doc tails below.
        for needle in ["145,914", "564", "133", "248"] {
            assert!(md.contains(needle), "report recount cell missing {needle}");
        }
        for doc in [UNSAFE_INV, COMP_INV, INVARIANTS] {
            let d = read_anchor(doc);
            assert!(
                d.contains("tcb-r1-corr recount row"),
                "{doc} missing the lane recount row"
            );
            assert!(d.contains("145,933"), "{doc} recount figure drifted");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
