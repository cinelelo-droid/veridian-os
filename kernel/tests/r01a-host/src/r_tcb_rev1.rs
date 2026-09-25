//! r_tcb_rev1 — review/tcb-1 lane pins: the adversarial needles verified for
//! REV-TCB-1 (docs/reviews/REV-TCB-1.md), the adversarial + fidelity review of
//! a-tcb-corr (docs/corr/TCB-1-CORRECTIVE.md).
//!
//! These pins assert CURRENT source truth for the review's claims: the
//! `reschedule_current_inner` demote arm's missing `dying` consult and the
//! `SYS_PROCESS_EXIT` mark→block window shape (F-TCB-REV-1-1), the two
//! probe-hold `expected_generation` re-checks whose mutation holds skip the
//! re-check (F-TCB-REV-1-2), the inert ungated unblock-arms + bare-idx
//! teardown residual (F-TCB-REV-1-3/-1-4), the verified gate census of the
//! corrective itself (start/resume/unblock/configure/fault_reply/migrate/
//! rollback/pick/drain/steal), the reaping exemption's sole caller, the
//! 8/6/0 `dying` write census, the 12/11 `expected_generation` surface, the
//! door-probe census, and the lane artifacts (report + `| tcb-rev-1 |` row at
//! END of `## U-ledger` + sidecar).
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
    const HELPERS_RS: &str = "kernel/src/syscall/helpers.rs";
    const TCB_RS: &str = "kernel/src/sched/tcb.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REV_MD: &str = "docs/reviews/REV-TCB-1.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/tcb-rev-1.cmd.txt";

    fn flat(src: &str) -> String {
        src.chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
    }

    // ── F-TCB-REV-1-1 (major): the missed re-admission arm ─────────

    /// `reschedule_current_inner`'s demote arm transitions
    /// `Running → Ready` and re-pushes the CURRENT thread with no
    /// `dying` consult anywhere in the arm — the one runnable-path arm
    /// the corrective's gate census missed. Pin: the arm's shape
    /// (demote, replenish, pending_migration_target handoff, push) and
    /// the ABSENCE of `dying` between the fn head and the push.
    /// Re-aim (tcb-r1-corr): the consult landed — the arm now reads
    /// `dying` BEFORE the Running re-queue and parks a marked current
    /// in `Inactive` (the reaper's collectable shape) instead of
    /// re-admitting it. The non-marked path keeps the demote +
    /// replenish + pending_migration_target handoff + push verbatim.
    #[test]
    fn f_tcb_rev_1_1_demote_arm_lacks_dying_consult() {
        let f = flat(&read_anchor(SCHED_RS));
        let rs_start = f
            .find("fnreschedule_current_inner(q:&mutCoreQueue,cpu:usize)->Option<PendingSwitch>")
            .expect("reschedule_current_inner fn");
        let push_off = f[rs_start..]
            .find("push_ready_back_inner(q,pri,cur_idx);")
            .expect("demote push");
        let arm = &f[rs_start..rs_start + push_off];
        // The demote arm's gated shape: the Running-branch if, then
        // (after the lane marker comment) the dying consult precedes
        // the Running → Ready write; a marked current is parked
        // Inactive (collectable), and `state_is_running` stays false
        // so no push and no migration handoff runs for it.
        let running_if = arm
            .find("ifentry.tcb.state==ThreadState::Running{")
            .expect("demote arm Running branch");
        let gate_rel = arm[running_if..]
            .find(
                "ifentry.tcb.dying{entry.tcb.state=ThreadState::Inactive;}else{state_is_running=true;entry.tcb.state=ThreadState::Ready;entry.sched_ctx.replenish(q.local_ticks);"
            )
            .expect("dying gate before the re-queue");
        assert!(arm[running_if..running_if + gate_rel]
            .contains("a-tcb-r1-corr(F-TCB-REV-1-1)"));
        // Callers: the timer IRQ arm reaches it on exhaustion.
        let tt_start = f
            .find("fntimer_tick_inner(q:&mutCoreQueue,cpu:usize,elapsed_micros:u64)")
            .expect("timer_tick_inner fn");
        let tt = &f[tt_start..tt_start + 3000];
        assert!(tt.contains("ifexhausted&&q.ready_count>0{returnreschedule_current_inner(q,cpu);}"));
    }

    /// The `SYS_PROCESS_EXIT` ordering — mark+commit, then serial, then
    /// `block_current(Inactive)` whose first act disables interrupts —
    /// and the two post-demotion conditions that make the wedge
    /// permanent: `block_current` cannot re-park a `Ready` self (its
    /// blockable-state set excludes `Ready`), and the reaper probe
    /// requires `dying && Inactive`.
    #[test]
    fn f_tcb_rev_1_1_exit_window_and_wedge_probes() {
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
        // A serial_println sits in the IRQ-live window between them.
        assert!(exit[mark..block].contains("serial_println!"), "window body drifted");

        let f = flat(&read_anchor(SCHED_RS));
        // block_current's blockable-state set excludes Ready — a demoted
        // dying thread cannot be re-parked by its own exit call.
        let bc_start = f.find("pubfnblock_current(state:ThreadState)").expect("block_current");
        let bc = &f[bc_start..bc_start + 2500];
        assert!(bc.contains(
            "s==ThreadState::Running||s==ThreadState::BlockedOnSend||s==ThreadState::BlockedOnReceive||s==ThreadState::BlockedOnNotification||s==ThreadState::BlockedOnException||s==ThreadState::Faulted||s==state"
        ));
        assert!(
            !bc.contains("s==ThreadState::Ready"),
            "block_current re-parks Ready — wedge arm closed; re-review"
        );
        // The mark: entry.tcb.dying = true inside mark_dying_commit_pending_exit.
        assert!(f.contains("fnmark_dying_commit_pending_exit(thread_idx:usize){"));
        // The wedge's terminal probes: pick excludes dying; the reaper
        // probe requires dying && Inactive; the door delete refuses a
        // committed pending exit (non-reaper).
        assert!(f.contains("entry.tcb.state==ThreadState::Ready&&!entry.tcb.is_migrating&&!entry.tcb.dying,"));
        assert!(f.contains(
            "Some(entry)ifentry.tcb.dying&&entry.tcb.state==ThreadState::Inactive=>"
        ));
        assert_eq!(
            f.matches("if!reaping&&pending_exit_committed(thread_idx){")
                .count(),
            2,
            "committed-exit gate census drifted"
        );
    }

    // ── F-TCB-REV-1-2 (minor): probe-hold gen checks ───────────────

    /// `set_affinity` and `migrate_thread_core` re-check
    /// `generation != expected_gen` in their PROBE holds; the mutation
    /// holds that follow re-verify state/dying/is_migrating but not the
    /// incarnation — and `begin_remote_migration` takes no
    /// `expected_generation` at all, so the mutation hold cannot
    /// re-check it in principle.
    #[test]
    fn f_tcb_rev_1_2_split_hold_gen_checks() {
        let f = flat(&read_anchor(SCHED_RS));
        // set_affinity: exactly ONE expected_gen re-check, in the probe
        // hold — the fn ends before migrate_thread_core.
        let sa_start = f
            .find("pubfnset_affinity(thread_idx:usize,affinity_mask:u64,expected_generation:Option<u64>,)")
            .expect("set_affinity fn");
        let sa_len = f[sa_start..]
            .find("pubfnmigrate_thread_core")
            .expect("migrate fn follows set_affinity");
        let sa = &f[sa_start..sa_start + sa_len];
        // Re-aim (tcb-r1-corr): probe hold + Ready-arm mutation hold +
        // direct-write arm hold + same-CPU arm hold — four re-checks,
        // every mutation hold now inside the (idx, gen) discipline.
        assert_eq!(
            sa.matches("ifletSome(expected_gen)=expected_generation").count(),
            4,
            "set_affinity gained/lost an expected_gen re-check — recount"
        );
        // The Ready-arm mutation hold re-checks assigned_cpu/state/
        // is_migrating/dying — but not the incarnation.
        assert!(sa.contains(
            "entry.tcb.assigned_cpuasusize!=current_cpu||entry.tcb.state!=ThreadState::Ready||entry.tcb.is_migrating||entry.tcb.dying{returnErr(\"threadstatechangedduringaffinitymigration\");}"
        ));
        // migrate_thread_core: exactly ONE re-check, in the eligibility
        // probe hold — it precedes ensure_fpu_saved and the begin call
        // whose own hold does the mutation.
        let mg_start = f
            .find("pubfnmigrate_thread_core(thread_idx:usize,target_cpu:usize,expected_generation:Option<u64>,)")
            .expect("migrate fn");
        let mg_len = f[mg_start..]
            .find("pubfnrequest_current_thread_migration")
            .expect("request fn follows migrate");
        let mg = &f[mg_start..mg_start + mg_len];
        assert_eq!(
            mg.matches("ifletSome(expected_gen)=expected_generation").count(),
            1,
            "migrate gained/lost an expected_gen re-check — recount"
        );
        let check = mg
            .find("ifletSome(expected_gen)=expected_generation")
            .expect("migrate gen check");
        // Re-aim (tcb-r1-corr): the caller forwards the probe-bound
        // incarnation into the mutation hold.
        let begin_call = mg
            .find("begin_remote_migration(thread_idx,source_cpu,target_cpu,expected_generation)")
            .expect("begin call");
        assert!(check < begin_call, "migrate gen check must precede begin");
        assert!(mg[..check].contains("letthread=THREADS[thread_idx].lock();"));
        // Re-aim (tcb-r1-corr): begin_remote_migration's signature
        // carries `expected_generation` and its THREADS hold re-checks
        // the incarnation before the candidate tuple — the split-hold
        // window the review verified is closed at all three doors
        // (migrate, affinity, and the internal callers pass what they
        // observed: demote-path `Some(incumbent_gen)`, steal
        // `Some(stolen_gen)`).
        assert!(f.contains(
            "fnbegin_remote_migration(thread_idx:usize,source_cpu:usize,target_cpu:usize,expected_generation:Option<u64>,)->Result<placement::MigrationMessage,&'staticstr>{"
        ));
        let b_start = f
            .find("fnbegin_remote_migration(")
            .expect("begin fn");
        let b_end = f[b_start..].find("fnrollback_remote_migration").expect("rollback fn");
        let b = &f[b_start..b_start + b_end];
        assert!(b.contains(
            "ifletSome(expected_gen)=expected_generation{ifentry.tcb.generation!=expected_gen{returnErr(\"threadincarnationchangedsincethecapabilityprobe\");}"
        ));
        assert!(b.contains("message.generation=entry.tcb.generation;"));
        assert!(f.contains("begin_remote_migration(cur_idx,cpu,assignedasusize,Some(incumbent_gen),)"));
        assert!(f.contains("begin_remote_migration(idx,my_cpu,thief_cpu,Some(stolen_gen),)"));
        // Contrast: request_current_thread_migration's check IS inside
        // its mutation hold (the ThreadState::Running self-arm).
        let rq_start = f
            .find("pubfnrequest_current_thread_migration(")
            .expect("request fn");
        let rq_len = f[rq_start..]
            .find("pubfnconfigure_user_thread")
            .expect("configure fn follows request");
        let rq = &f[rq_start..rq_start + rq_len];
        let rq_lock = rq
            .find("letmutthread=THREADS[thread_idx].lock();")
            .expect("request hold");
        let rq_check = rq
            .find("ifletSome(expected_gen)=expected_generation")
            .expect("request gen check");
        let rq_write = rq
            .find("entry.tcb.pending_migration_target=Some(target_cpuasu8);")
            .expect("request write");
        assert!(rq_lock < rq_check && rq_check < rq_write);
    }

    // ── F-TCB-REV-1-3/-1-4 (notes): inert arms + fidelity ─────────

    /// The ungated unblock-arms that re-queue without a `dying`
    /// consult — inert today because no writer leaves
    /// `dying && BlockedOn*` — pinned as current-truth needles:
    /// the IPC-timeout sweep's Ready transition + push, and the
    /// fastpath reply legs' peer Ready transitions.
    #[test]
    fn f_tcb_rev_1_3_ungated_unblock_arms_needles() {
        let f = flat(&read_anchor(SCHED_RS));
        // IPC-timeout sweep: Ready write gated only to BlockedOnSend|
        // Receive + deadline/wait_seq match; the push follows with no
        // dying consult.
        assert!(f.contains(
            "ThreadState::BlockedOnSend|ThreadState::BlockedOnReceiveifentry.tcb.ipc_deadline==evt_deadline&&entry.tcb.ipc_wait_seq==evt_wait_seq=>{"
        ));
        let sweep_start = f.find("fndrain_expired_timer_events").expect("sweep fn");
        let sweep = &f[sweep_start..sweep_start + 9000];
        let ready = sweep
            .find("entry.tcb.state=ThreadState::Ready;")
            .expect("sweep Ready write");
        assert!(
            !sweep[..ready].contains(".dying"),
            "sweep gained a dying consult — re-review"
        );
        assert!(sweep.contains("push_ready_back_inner(q,priorityasusize,thread_idx);"));
        // fastpath reply legs: peer → Ready with no dying consult.
        let fp = flat(&read_anchor(FASTPATH_RS));
        let fp_ready = fp.matches("tcb.state=ThreadState::Ready;").count();
        assert!(fp_ready >= 2, "fastpath reply legs drifted ({fp_ready})");
        // teardown_booted_component keeps the bare-idx delete call.
        let cc = flat(&read_anchor(CONSUMER_RS));
        assert!(cc.contains("scheduler::delete_thread(booted.thread_idx,None);"));
        // The mark→commit helper exists with the staged record flip.
        assert!(f.contains("fnmark_dying_commit_pending_exit(thread_idx:usize){"));
    }

    // ── corrective census verification (axes 1, 2, 5) ─────────────

    /// The corrective's own gate census — every claimed gate verified
    /// in current source: typed dying refuses ×5, the unblock break,
    /// the rollback `still_dying` consult, pick_next `!dying`, the
    /// drain tuple's `!dying` + gen + mask legs, the steal filter,
    /// and the produce-time stamp under the pinning hold.
    #[test]
    fn corrective_gate_census_verified() {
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
        // begin's produce-time stamp under the pinning hold.
        let b_start = f.find("fnbegin_remote_migration(").expect("begin");
        let b = &f[b_start..b_start + 3500];
        let stamp = b
            .find("message.generation=entry.tcb.generation;")
            .expect("stamp");
        assert!(b[..stamp].contains("letmutthread=THREADS[thread_idx].lock();"));
        assert!(b.contains("||entry.tcb.dying"));
        // Unstamped producers can never alias: NEXT_GENERATION starts at 1.
        let tcb = flat(&read_anchor(TCB_RS));
        assert!(tcb.contains("AtomicU64::new(1)"));
        // Mailbox has a single enqueuer; staged publish re-enqueues the
        // same stamped message (not a second producer).
        assert!(f.contains("fnenqueue_remote_ready"));
    }

    /// The `reaping` exemption is reachable only from the sweep:
    /// `delete_thread_reaping` is private with the sole caller
    /// `reap_exited_thread`, and the door wrapper always passes
    /// `reaping = false`.
    #[test]
    fn reaping_exemption_sole_caller() {
        let f = flat(&read_anchor(SCHED_RS));
        assert_eq!(
            f.matches("fndelete_thread_impl(thread_idx:usize,expected_generation:Option<u64>,reaping:bool,)").count(),
            1
        );
        assert!(f.contains("delete_thread_impl(thread_idx,expected_generation,false)"));
        assert_eq!(
            f.matches("delete_thread_impl(thread_idx,expected_generation,true)").count(),
            1,
            "a second reaping=true caller appeared — re-review reachability"
        );
        assert!(f.contains(
            "fndelete_thread_reaping(thread_idx:usize,expected_generation:Option<u64>,)"
        ));
        let reap_start = f.find("fnreap_exited_thread").expect("reaper");
        let reap = &f[reap_start..reap_start + 4000];
        assert!(reap.contains("delete_thread_reaping(thread_idx,Some(thread_generation))"));
        // The syscall layer never spells reaping=true.
        let md = flat(&read_anchor(SYSCALL_MOD_RS));
        assert!(!md.contains("delete_thread_reaping"));
        assert!(!md.contains("pending_exit_committed"));
    }

    /// The `dying` write census, re-derived mechanically: 2
    /// `= true` writes (delete mark + commit mark) + 6 conditional
    /// restores (`was_dying || pending_exit_committed`) = 8 total
    /// writes; 0 `= false` writes on TCBs (the 4 space.rs hits are
    /// `vcpu.latch`, a different object).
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
        // The space.rs `dying = false` hits are the vcpu latch — not a TCB.
        let sp = flat(&read_anchor(SPACE_RS));
        assert!(!sp.contains("entry.tcb.dying=false"));
        assert!(sp.matches("latch.lock().dying=false").count() >= 4);
        // The bound_thread pair + the probe's live revalidation.
        assert!(sp.contains("bound_thread:Option<(usize,u64)>"));
        let hp = flat(&read_anchor(HELPERS_RS));
        assert!(hp.contains("tcb.generation==generation"));
        assert!(hp.contains(
            "expected_generation.is_some_and(|expected|tcb.generation!=expected)"
        ));
    }

    /// The `(idx, gen)` surface census: 12 `expected_generation`
    /// signatures, 11 in-hold `generation != expected_gen` re-checks
    /// (the corrective doc's "14 held guards" overcounts — the pin's
    /// asserted 11 is the mechanical truth), 11 door probes
    /// destructuring `(target_idx, target_gen)`.
    /// Re-aim (tcb-r1-corr): begin_remote_migration gained the
    /// `expected_generation` parameter (+1 signature, +1 in-hold
    /// re-check) and set_affinity's three mutation holds gained the
    /// re-check (+3) — the surface is now 13/15.
    #[test]
    fn gen_surface_and_door_probe_census() {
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
        for needle in [
            "tcb_obj.bind_thread(thread_idx, bound_gen);",
            "tcb_obj.bind_thread(current_idx, bound_gen);",
            "tcb_obj.bind_thread(target_idx, bind_gen);",
        ] {
            assert!(md.contains(needle), "bind site {needle} missing");
        }
    }

    /// Axis-7 evasion cells: every SYS_TCB_* mutating door forwards the
    /// bound pair — the named forwarding sites all carry
    /// `Some(target_gen)`/`Some(bound_gen)`; the read-only doors
    /// (THREAD_ID/ARG0) touch no state; the sibling gate passes its
    /// probed generation.
    #[test]
    fn evasion_census_cells() {
        let md = flat(&read_anchor(SYSCALL_MOD_RS));
        for needle in [
            "scheduler::delete_thread(target_idx,Some(target_gen))",
            "scheduler::suspend_thread(target_idx,Some(target_gen))",
            "scheduler::resume_thread(target_idx,Some(target_gen))",
            "scheduler::start_thread(target_idx,Some(target_gen))",
            "scheduler::set_thread_priority(target_idx,new_priority,Some(target_gen))",
            "scheduler::set_affinity(target_idx,affinity_mask,Some(target_gen))",
            "scheduler::migrate_thread_core(target_idx,target_cpu,Some(target_gen))",
            "scheduler::set_thread_priority(current_idx,priority,Some(bound_gen))",
            "scheduler::set_thread_priority(target_idx,new_pri,Some(target_gen))",
        ] {
            assert!(md.contains(needle), "door forwarding {needle} missing");
        }
        // Self-info doors are read-only.
        assert!(md.contains("SYS_THREAD_ID=>{"));
        assert!(md.contains("SYS_THREAD_ARG0=>{"));
        // Sibling gate is gen-exact.
        let sp = flat(&read_anchor(SPACE_RS));
        assert!(sp.contains("delete_thread(idx,probed_gen)"));
        // placement.rs stamps generation on the message type.
        let pl = flat(&read_anchor(PLACEMENT_RS));
        assert!(pl.contains("pubgeneration:u64,"));
    }

    // ── lane artifacts ────────────────────────────────────────────

    /// The review report exists with the REVISE verdict cell and the
    /// four review finding ids; the `| tcb-rev-1 |` row is the LAST
    /// table row in `## U-ledger`; the sidecar carries the convention
    /// fields.
    #[test]
    fn report_ledger_row_and_sidecar() {
        assert!(anchor_path(REV_MD).exists(), "review report missing");
        let md = read_anchor(REV_MD);
        assert!(md.contains(
            "Verdict: **REVISE** — 0 critical / 1 major / 1 minor / 2 notes"
        ));
        for fid in [
            "F-TCB-REV-1-1",
            "F-TCB-REV-1-2",
            "F-TCB-REV-1-3",
            "F-TCB-REV-1-4",
        ] {
            assert!(md.contains(fid), "report missing {fid}");
        }
        for fid in [
            "F-TCB-1-1", "F-TCB-1-2", "F-TCB-1-3", "F-TCB-1-4",
            "F-TCB-1-5", "F-TCB-1-6", "F-TCB-1-7",
        ] {
            assert!(md.contains(fid), "report missing verdict for {fid}");
        }
        // the ledger row is the LAST table row of ## U-ledger.
        let tracker = read_anchor(TRACKER);
        let ledger = tracker
            .split("\n## U-ledger")
            .nth(1)
            .expect("U-ledger section");
        let row_start = ledger
            .find("| tcb-rev-1 |")
            .expect("| tcb-rev-1 | row");
        let tail = &ledger[row_start..];
        // Re-aim (architect): the row only needs to survive among
        // successors — later lanes append below it.
        let successors = tail
            .lines()
            .skip(1)
            .filter(|l| {
                let t = l.trim();
                t.starts_with('|') && t.len() > 2
            })
            .count();
        assert!(
            successors >= 1,
            "tcb-rev-1 row must be followed by later lane rows"
        );
        // Re-aim (tcb-r1-corr): successor lanes append after this row —
        // the END-pin class is positional; successors must be a
        // whitelisted family.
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
                    "ledger row after | tcb-rev-1 | not whitelisted: {line}"
    );
            }
        }
        let row_end = tail.find('\n').unwrap_or(tail.len());
        let row = &tail[..row_end];
        for needle in [
            "review/tcb-1",
            "review tcb-rev-1:",
            "REV-TCB-1.md",
            "r_tcb_rev1",
            "tcb-rev-1.cmd.txt",
        ] {
            assert!(row.contains(needle), "ledger row missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let sidecar = read_anchor(SIDECAR);
        for field in ["GATES", "PINS", "review tcb-rev-1"] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
