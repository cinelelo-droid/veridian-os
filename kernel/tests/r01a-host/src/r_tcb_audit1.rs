// r_tcb_audit1 — audit-tcb-1 lane pins: freeze CURRENT truth for the
// TCB surface audit (docs/audits/AUDIT-REPORT-TCB-1.md): the report's
// shape and verdict, the generation-producer census (1/1/4 write
// sites), the `dying` write census (5 sites, 0 `= false`, the
// `was_dying || pending_exit_committed` conditional-restore shape),
// the per-finding code anchors (mailbox drain tuple lacking slot
// generation + no `is_migrating` delete gate; unconditional
// `state = Inactive` clobber; no `dying` gate on re-admission paths or
// `pick_next_inner`; occupancy-only idx probes; the commit-agnostic
// pending-exit release; idx-keyed PI records; the mask-blind migrate
// path), plus the ledger-row-END + sidecar + README-tally pins.
// Pins assert CURRENT truth, never claimed-truth.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};

    const REPORT_MD: &str = "docs/audits/AUDIT-REPORT-TCB-1.md";
    const README_MD: &str = "docs/audits/README.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-tcb-1.cmd.txt";

    const TCB_RS: &str = "kernel/src/sched/tcb.rs";
    const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
    const PLACEMENT_RS: &str = "kernel/src/sched/placement.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const SYSCALL_MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const HELPERS_RS: &str = "kernel/src/syscall/helpers.rs";
    const LOADER_RS: &str = "kernel/src/loader/mod.rs";

    fn flat(src: &str) -> String {
        src.chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
    }

    // ── report shape ────────────────────────────────────────────────

    #[test]
    fn report_present_with_surface_rows_sections_and_verdict() {
        let md = read_anchor(REPORT_MD);
        assert!(md.contains("AUDIT-REPORT-TCB-1"));
        assert!(md.contains("cdb9d59b"), "report names audited tree");
        assert!(md.contains("nineteenth external adversarial audit"));
        assert!(md.contains("findings-filed"));
        assert!(md.contains("0c/3M/4m/0n"), "severity tally pinned");
        for s in [
            "## A. Surfaces table",
            "## B. Surface dispositions",
            "## Findings",
            "## Notes (A-TCB-1)",
            "## C. Coverage matrix",
            "## D. Reproduction notes",
            "## E. Findings summary",
            "## F. Context register",
            "## G. Gaps",
            "## H. Recommendations",
            "## I. Verdict command summary",
        ] {
            assert!(md.contains(s), "missing section {s}");
        }
        for surf in [
            "the TCB object",
            "lifecycle doors",
            "lifecycle state machine",
            "generation discipline",
            "dying",
            "pending_exit",
            "migration",
            "pending_ipc",
            "fault_handler",
            "syscall_frame",
            "fpu_owner",
            "loader/mod.rs",
            "unsafe census",
        ] {
            assert!(md.contains(surf), "missing surface {surf}");
        }
        for fid in [
            "#### F-TCB-1-1", "#### F-TCB-1-2", "#### F-TCB-1-3",
            "#### F-TCB-1-4", "#### F-TCB-1-5", "#### F-TCB-1-6",
            "#### F-TCB-1-7",
        ] {
            assert!(md.contains(fid), "missing finding {fid}");
        }
        for note in [
            "A-TCB-1-1", "A-TCB-1-2", "A-TCB-1-3", "A-TCB-1-4",
            "A-TCB-1-5", "A-TCB-1-6", "A-TCB-1-7", "A-TCB-1-8",
            "A-TCB-1-9", "A-TCB-1-10", "A-TCB-1-11",
        ] {
            assert!(md.contains(note), "missing note {note}");
        }
    }

    #[test]
    fn findings_carry_all_fields() {
        let md = read_anchor(REPORT_MD);
        for fid in [
            "F-TCB-1-1", "F-TCB-1-2", "F-TCB-1-3", "F-TCB-1-4",
            "F-TCB-1-5", "F-TCB-1-6", "F-TCB-1-7",
        ] {
            let start = md
                .find(&format!("#### {fid}"))
                .unwrap_or_else(|| panic!("{fid} missing"));
            let rest = &md[start..];
            let end = rest.find("\n#### F-").unwrap_or(rest.len());
            let block = &rest[..end];
            for field in [
                "**surface:**",
                "**stream:**",
                "**reach:**",
                "**bound analysis:**",
                "**severity + trigger sketch:**",
                "**owner suggestion:**",
            ] {
                assert!(block.contains(field), "{fid} missing {field}");
            }
            assert!(
                flat(block).contains("Auditlanedoesnotfix"),
                "{fid} missing audit disclaimer"
            );
        }
    }

    // ── generation-producer census ──────────────────────────────────

    #[test]
    fn generation_producers_census() {
        let tcb = flat(&read_anchor(TCB_RS));
        // generation: single producer, NEXT_GENERATION atomic at Tcb::new.
        assert!(tcb.contains(
            "tcb.generation=NEXT_GENERATION.fetch_add(1,core::sync::atomic::Ordering::Relaxed);"
        ));
        assert!(tcb.contains(
            "staticNEXT_GENERATION:core::sync::atomic::AtomicU64=core::sync::atomic::AtomicU64::new(1);"
        ));
        assert!(tcb.contains("pubgeneration:u64,"));
        // migration_generation: per-TCB, reset to 0 on every new occupant.
        assert!(tcb.contains("pubmigration_generation:u64,"));
        assert!(tcb.contains("migration_generation:0,"));
        // vspace_generation field + re-salt sites.
        assert!(tcb.contains("pubvspace_generation:u64,"));
        let sched = flat(&read_anchor(SCHED_RS));
        // migration_generation's single producer site.
        assert!(sched.contains(
            "entry.tcb.migration_generation=entry.tcb.migration_generation.wrapping_add(1);"
        ));
        assert!(sched.contains("letlocal_sequence=entry.tcb.migration_generation;"));
        // vspace_generation re-salt sites (idle, create, configure).
        let salt = "vspace_generation=crate::mm::vmm::vspace_generation_of";
        let mut count = 0usize;
        let mut rest = sched.as_str();
        while let Some(p) = rest.find(salt) {
            count += 1;
            rest = &rest[p + salt.len()..];
        }
        assert!(count >= 3, "vspace_generation re-salt sites < 3: {count}");
        // the commit gates DO carry slot-generation revalidation.
        assert!(sched.contains("entry.tcb.generation==generation"));
    }

    // ── dying/pending_exit write census ─────────────────────────────

    /// Re-aim (a-tcb-corr): the census grew — delete_thread_impl's
    /// authoritative loop gained three new gate refuses (incarnation,
    /// committed pending-exit, is_migrating), each restoring the mark
    /// through the same conditional shape: 8 `entry.tcb.dying =`
    /// writes, 6 conditional restores.
    #[test]
    fn dying_write_census_eight_writes_six_restores() {
        let sched = read_anchor(SCHED_RS);
        // eight production `entry.tcb.dying =` writes (mark + 6
        // conditional restores + exit mark).
        let needle = "entry.tcb.dying = ";
        let mut count = 0usize;
        let mut rest = sched.as_str();
        while let Some(p) = rest.find(needle) {
            count += 1;
            rest = &rest[p + needle.len()..];
        }
        assert_eq!(count, 8, "dying write census drifted: {count}");
        // the delete mark + the exit mark.
        assert!(sched.contains("was_dying = entry.tcb.dying;"));
        let f = flat(&sched);
        // the six conditional restores share the committed-flag shape.
        let shape = "entry.tcb.dying=was_dying||pending_exit_committed(thread_idx);";
        let mut restores = 0usize;
        let mut rest2 = f.as_str();
        while let Some(p) = rest2.find(shape) {
            restores += 1;
            rest2 = &rest2[p + shape.len()..];
        }
        assert_eq!(restores, 6, "conditional-restore census drifted: {restores}");
        // the exit mark + commit under one THREADS hold.
        assert!(f.contains("pubfnmark_dying_commit_pending_exit(thread_idx:usize)"));
        assert!(f.contains("slot.3=true;"));
        assert!(f.contains("fnpending_exit_committed(thread_idx:usize)->bool"));
        // zero `tcb.dying = false` anywhere on a TCB.
        assert!(
            !f.contains("tcb.dying=false"),
            "a `dying = false` write appeared on a TCB"
        );
    }

    // ── F-TCB-1-1: mailbox lacks slot generation; delete lacks is_migrating gate

    /// F-TCB-1-1 — Re-aim (a-tcb-corr): FIXED. The drain revalidation
    /// tuple now carries `entry.tcb.generation == message.generation`
    /// (stamped at produce time), `!entry.tcb.dying`, and the
    /// `affinity_mask & (1u64 << cpu)` consult; `delete_thread_impl`
    /// refuses `is_migrating` typed in BOTH the preflight and the
    /// authoritative loop.
    #[test]
    fn f_tcb_1_1_drain_tuple_carries_slot_generation_and_gates() {
        let sched = read_anchor(SCHED_RS);
        let f = flat(&sched);
        // the drain revalidation tuple stands as censused — now WITH
        // slot generation, !dying, and the mask consult.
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
            assert!(f.contains(needle), "drain tuple member {needle} changed");
        }
        // delivery writes assigned_cpu + clears migration fields.
        for needle in [
            "entry.tcb.assigned_cpu=cpuasu8;",
            "entry.tcb.is_migrating=false;",
            "entry.tcb.migration_sequence=0;",
        ] {
            assert!(f.contains(needle), "delivery write {needle} changed");
        }
        // the mailbox message carries the stamped slot generation.
        let pl = flat(&read_anchor(PLACEMENT_RS));
        assert!(pl.contains("pubgeneration:u64,"));
        assert!(f.contains("message.generation=entry.tcb.generation;"));
        // begin_remote_migration's is_migrating refuse + counter bump.
        for needle in [
            "ifentry.tcb.is_migrating{returnErr(\"threadisalreadymigrating\");}",
            "entry.tcb.migration_sequence=message.sequence;",
            "entry.tcb.migration_destination=Some(target_cpuasu8);",
        ] {
            assert!(f.contains(needle), "begin_remote_migration {needle} changed");
        }
        // delete's gate list: switch_out_pending/current/active_vcpu
        // present — and is_migrating is now refused typed in the
        // preflight AND the authoritative loop.
        let del_start = f.find("fndelete_thread_impl").expect("delete impl");
        let del = &f[del_start..del_start + 14000];
        assert!(del.contains("entry.tcb.switch_out_pending.is_some()"));
        assert!(del.contains("q.current==Some(thread_idx)"));
        assert!(del.contains("entry.tcb.active_vcpu.load(Ordering::Acquire)!=0"));
        assert_eq!(
            del.matches("threadhasamigrationinflight").count(),
            2,
            "is_migrating gate census drifted"
        );
        // placement message shape: sequence = (tcb_id << 32) | local_seq.
        assert!(pl.contains("checksum"));
    }

    // ── F-TCB-1-2: configure forces Inactive from every non-Running state

    /// F-TCB-1-2 — Re-aim (a-tcb-corr): FIXED. configure refuses every
    /// non-Inactive state typed (`cannot configure a non-inactive
    /// thread`) plus the dying mark (`cannot configure a dying
    /// thread`) — the sanctioned "refuse" arm: state is never
    /// overwritten while links exist.
    #[test]
    fn f_tcb_1_2_configure_refuses_non_inactive_state() {
        let sched = read_anchor(SCHED_RS);
        let f = flat(&sched);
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
        // the unconditional clobber is gone — the Running-only refuse
        // is subsumed by the non-Inactive gate.
        assert!(!cfg.contains("cannotconfigurerunningthread"));
        // the CONFIGURE door arm exists.
        let md = read_anchor(SYSCALL_MOD_RS);
        assert!(md.contains("SYS_TCB_CONFIGURE => {"));
        // pick_next_inner's runnable tuple — the orphan's skip
        // mechanism, now with the `!dying` conjunct.
        assert!(f.contains(
            "entry.tcb.state==ThreadState::Ready&&!entry.tcb.is_migrating&&!entry.tcb.dying,"
        ));
    }

    // ── F-TCB-1-3: no `dying` gate on re-admission paths ──────────────

    /// F-TCB-1-3 — Re-aim (a-tcb-corr): FIXED. Every re-admission
    /// path gates `dying`: start/resume/configure/fault-reply/migrate
    /// refuse typed, unblock drops the wake in place (`break`), the
    /// rollback re-push is conditioned on `!still_dying`, and both
    /// `pick_next_inner`'s runnable tuple and the steal tuple carry
    /// `!entry.tcb.dying`.
    #[test]
    fn f_tcb_1_3_readmission_paths_gate_dying() {
        let sched = read_anchor(SCHED_RS);
        let f = flat(&sched);
        // start_thread: admits Inactive/Suspended, dying refuses.
        let st_start = f.find("pubfnstart_thread").expect("start_thread");
        let st = &f[st_start..st_start + 4000];
        assert!(st.contains(
            "ifentry.tcb.state!=ThreadState::Inactive&&entry.tcb.state!=ThreadState::Suspended{returnErr(\"threadisalreadystarted/active\");}"
        ));
        assert!(st.contains("returnErr(\"cannotstartadyingthread\");"));
        assert!(st.contains("entry.tcb.state=ThreadState::Ready;"));
        // resume_thread: Suspended -> Ready + push, dying refuses.
        let rs_start = f.find("pubfnresume_thread").expect("resume_thread");
        let rs = &f[rs_start..rs_start + 4000];
        assert!(rs.contains(
            "ifentry.tcb.state!=ThreadState::Suspended{returnErr(\"threadisnotsuspended\");}"
        ));
        assert!(rs.contains("returnErr(\"cannotresumeadyingthread\");"));
        // unblock_thread: BlockedOn* -> Ready + push, a marked thread's
        // wake is dropped in place.
        let ub_start = f.find("pubfnunblock_thread").expect("unblock_thread");
        let ub = &f[ub_start..ub_start + 5000];
        assert!(ub.contains("ifentry.tcb.dying{break;}"));
        assert!(ub.contains("entry.tcb.state=ThreadState::Ready;"));
        assert!(ub.contains("push_ready_back_inner(&mutq,pri,thread_idx);"));
        // pick_next_inner's tuple carries the `!dying` conjunct.
        let pk_start = f.find("fnpick_next_inner").expect("pick_next");
        let pk = &f[pk_start..pk_start + 2000];
        assert!(pk.contains(
            "entry.tcb.state==ThreadState::Ready&&!entry.tcb.is_migrating&&!entry.tcb.dying,"
        ));
        // the rollback re-push conditions on the post-mark read, and
        // the steal tuple carries the same conjunct.
        assert!(f.contains("letstill_dying=entry.tcb.dying;"));
        assert!(f.contains(
            "if!still_dying{push_ready_back_inner(&mutsource_queue,priority,thread_idx);}"
        ));
        assert!(f.contains(
            "&&!entry.tcb.dying&&(entry.tcb.affinity_mask&(1<<thief_cpu))!=0"
        ));
        // the reaper's order: destroy_vspace BEFORE the reaping delete.
        let reap_start = f.find("fnreap_exited_thread").expect("reaper");
        let reap = &f[reap_start..reap_start + 4000];
        let dpos = reap
            .find("destroy_vspace(vspace,vspace_gen)")
            .expect("destroy call");
        let lpos = reap
            .find("delete_thread_reaping(thread_idx,Some(thread_generation))")
            .expect("reaping delete call");
        assert!(dpos < lpos, "reaper ordering changed");
        // the exit path: mark+commit then block_current(Inactive).
        let md = read_anchor(SYSCALL_MOD_RS);
        assert!(md.contains("mark_dying_commit_pending_exit(self_idx);"));
        assert!(md.contains("block_current(ThreadState::Inactive);"));
    }

    // ── F-TCB-1-4: occupancy-only idx probes ──────────────────────────

    /// F-TCB-1-4 — Re-aim (a-tcb-corr): FIXED. Both probes bind
    /// (idx, generation): `bound_tcb_thread_idx` returns the pair with
    /// occupancy AND incarnation revalidation inside the hold, and
    /// `thread_idx_by_tid` witnesses `Some((idx, entry.tcb.generation))`.
    /// Every door mutator takes `expected_generation: Option<u64>` and
    /// re-checks inside its own hold; the unbind sweep is
    /// generation-exact, so a fresh same-idx bind is never
    /// over-cleared.
    #[test]
    fn f_tcb_1_4_idx_probes_bind_generation() {
        let hp = flat(&read_anchor(HELPERS_RS));
        // bound_tcb_thread_idx: the pair is returned only while the
        // probed incarnation still occupies the slot.
        assert!(hp.contains("fnbound_tcb_thread_idx"));
        assert!(hp.contains("->Result<(usize,u64),&'staticstr>"));
        assert!(hp.contains("tcb.generation==generation"));
        let sched = flat(&read_anchor(SCHED_RS));
        // thread_idx_by_tid returns the (idx, gen) pair — the witness
        // the doors pass through to the mutators.
        assert!(sched.contains("pubfnthread_idx_by_tid(tid:u64)->Option<(usize,u64)>"));
        assert!(sched.contains(
            "ifentry.tcb.tid==tid&&entry.tcb.tid!=Tcb::PLACEHOLDER_TID{returnSome((idx,entry.tcb.generation));}"
        ));
        // the mutator convention: an Option<u64> incarnation witness
        // plus the in-hold re-check.
        assert!(sched.contains("expected_generation:Option<u64>"));
        assert!(sched.contains("entry.tcb.generation!=expected_gen"));
        assert!(sched.contains(
            "\"threadincarnationchangedsincethecapabilityprobe\""
        ));
        // SYS_TCB_MIGRATE binds the pair and hands it through.
        let md = read_anchor(SYSCALL_MOD_RS);
        assert!(md.contains("SYS_TCB_MIGRATE => {"));
        assert!(md.contains("thread_idx_by_tid(target_tid)"));
        // the sweep's unbind is (idx, gen)-exact.
        let sp = flat(&read_anchor(SPACE_RS));
        assert!(sp.contains(
            "iftcb.bound_thread()==Some((expected_idx,expected_generation)){tcb.unbind_thread();}"
        ));
        assert!(sp.contains("bound_thread:Option<(usize,u64)>"));
        // BIND_THREAD's in-hold tid re-verify survives — now extended
        // to the generation.
        assert!(md.contains("SYS_TCB_BIND_THREAD => {"));
    }

    // ── F-TCB-1-5: racing delete releases the committed exit record ───

    /// F-TCB-1-5 — Re-aim (a-tcb-corr): FIXED. `delete_thread_impl`
    /// refuses a door delete while the pending-exit record is
    /// committed — preflight AND authoritative loop, `!reaping`
    /// exempting the reaper's own erase. `release_pending_exit` stays
    /// commit-agnostic (the record is only ever consumed by the reaper
    /// now); the commit survives a racing DELETE.
    #[test]
    fn f_tcb_1_5_delete_refuses_committed_pending_exit() {
        let sched = read_anchor(SCHED_RS);
        let f = flat(&sched);
        // release_pending_exit clears the slot unconditionally — no commit consult.
        assert!(f.contains("pubfnrelease_pending_exit(thread_idx:usize)"));
        assert!(f.contains(
            "*slot=(usize::MAX,crate::mm::address::PhysAddr::ZERO,0,false);"
        ));
        // delete calls it on the erase path.
        let del_start = f.find("fndelete_thread_impl").expect("delete impl");
        let del = &f[del_start..del_start + 14000];
        assert!(del.contains("release_pending_exit(thread_idx);"));
        // the committed record refuses a door delete at BOTH gates; the
        // reaper's own erase is exempt.
        assert_eq!(
            del.matches("if!reaping&&pending_exit_committed(thread_idx){").count(),
            2,
            "committed-pending-exit gate census drifted"
        );
        assert!(del.contains("threadhasacommittedpendingexit"));
        // the record shape: (idx, vspace, vspace_gen, committed).
        assert!(f.contains(
            "*slot=(thread_idx,vspace,vspace_generation,false);"
        ));
        // the reaper is the only destroy caller for the record.
        let reap_start = f.find("fnreap_exited_thread").expect("reaper");
        let reap = &f[reap_start..reap_start + 4000];
        assert!(reap.contains("crate::mm::vmm::destroy_vspace(vspace,vspace_gen)"));
        // the reaper's ready probe keys on dying && Inactive.
        assert!(f.contains(
            "entry.tcb.dying&&entry.tcb.state==ThreadState::Inactive"
        ));
    }

    // ── F-TCB-1-6: PI records are idx-keyed ───────────────────────────

    /// F-TCB-1-6 — Re-aim (a-tcb-corr): disposition = CARRY. The
    /// `pi-inheritance` feature is OFF (`kernel/Cargo.toml`), so the
    /// sanctioned disposition names the carry verbatim in the
    /// corrective report; the graft surface is bounded meanwhile —
    /// `pi_move_donation`'s donor arm guards `!entry.tcb.dying`.
    #[test]
    fn f_tcb_1_6_pi_records_are_idx_keyed() {
        let sched = read_anchor(SCHED_RS);
        let f = flat(&sched);
        // donation records store bare usize idx — no generation anywhere.
        assert!(f.contains("entry.tcb.pi_donated_to"));
        assert!(f.contains("entry.tcb.donated_by"));
        let tcb = flat(&read_anchor(TCB_RS));
        assert!(tcb.contains("pi_donated_to"));
        // delete's sole release is the pi_donated_to link.
        let del_start = f.find("pubfndelete_thread").expect("delete fn");
        let del = &f[del_start..del_start + 14000];
        assert!(del.contains("letpi_dead_link=entry.tcb.pi_donated_to.take();"));
        // pi_release_at keys on raw idx.
        assert!(f.contains("apply_release(entry.tcb.donated_by,donor)"));
        // endpoint's pi_counterpart is a bare Option<usize>.
        let ep = flat(&read_anchor("kernel/src/ipc/endpoint.rs"));
        assert!(ep.contains("pi_counterpart:Option<usize>,"));
    }

    // ── F-TCB-1-7: migrate path never consults affinity_mask ──────────

    /// F-TCB-1-7 — Re-aim (a-tcb-corr): FIXED. `migrate_thread_core`
    /// refuses a destination outside `affinity_mask` typed, and the
    /// drain consults the mask before any queue write — both paths
    /// now agree with `request_current_thread_migration` and the
    /// steal arm.
    #[test]
    fn f_tcb_1_7_migrate_consults_affinity_mask() {
        let sched = read_anchor(SCHED_RS);
        let f = flat(&sched);
        // migrate_thread_core: the mask consult sits inside the first
        // hold (bounded at request_current_thread_migration).
        let mg_start = f.find("pubfnmigrate_thread_core").expect("migrate fn");
        let rq_start = f
            .find("pubfnrequest_current_thread_migration")
            .expect("request fn");
        let mg = &f[mg_start..rq_start];
        assert!(mg.contains(
            "ifentry.tcb.affinity_mask&(1u64<<target_cpu)==0{"
        ));
        // drain: the mask consult is part of the revalidation tuple.
        let dr_start = f.find("fndrain_push_mailbox").expect("drain fn");
        let dr_end = f[dr_start..]
            .find("fnremove_from_ready_queues_inner")
            .expect("drain end");
        let dr = &f[dr_start..dr_start + dr_end];
        assert!(dr.contains("entry.tcb.affinity_mask&(1u64<<cpu)!=0"));
        // request_current_thread_migration DOES enforce the mask.
        let rq = &f[rq_start..rq_start + 3000];
        assert!(rq.contains("affinity_mask&(1u64<<target_cpu)==0"));
        // the steal path consults the mask.
        assert!(f.contains("entry.tcb.affinity_mask&(1<<thief_cpu)"));
    }

    // ── conformant anchors ──────────────────────────────────────────

    #[test]
    fn conformant_anchors_stand() {
        let sched = flat(&read_anchor(SCHED_RS));
        // alloc_slot + reserved_placeholder (tid 0 / gen 0) legs.
        let tcb = flat(&read_anchor(TCB_RS));
        assert!(tcb.contains("pubconstPLACEHOLDER_TID:u64=0;"));
        assert!(tcb.contains("fnreserved_placeholder()"));
        // commit gates carry gen+state+!timed_out.
        assert!(sched.contains("entry.tcb.generation==generation"));
        assert!(sched.contains("&&!entry.tcb.ipc_timed_out"));
        // suspend's pre-block-window refuse + cancel arm.
        assert!(sched.contains(
            "ifq.current==Some(thread_idx){breakErr(\"threadisinsideitspre-blockwindow—retryonceitparks\",);}"
        ));
        // delete's fpu_owner sweep on EVERY queue (per-queue guard).
        let del_start = sched.find("pubfndelete_thread").expect("delete fn");
        let del = &sched[del_start..del_start + 14000];
        assert!(del.contains("forqueueinCORE_QUEUES.iter()"));
        assert!(del.contains("guard.fpu_owner==Some(thread_idx)"));
        assert!(del.contains("guard.fpu_owner=None;"));
        // bound-object capture-before-erase + post-erase sweep.
        assert!(del.contains("tcb_objects_bound_to_thread"));
        assert!(del.contains("unbind_all_tcb_objects_bound_to"));
        // the loader handoff: create_user_thread pushes BSP-ready.
        let ld = flat(&read_anchor(LOADER_RS));
        assert!(ld.contains("crate::sched::scheduler::create_user_thread("));
        assert!(ld.contains("RootCspaceProfile::SystemManager"));
        // SYS_TCB_CREATE double bind-check + delete-on-fail.
        // Re-aim (a-tcb-corr): the rollback passes an explicit None
        // incarnation witness (internal caller, no bound probe).
        let md = read_anchor(SYSCALL_MOD_RS);
        assert!(md.contains("TCB object already bound to a thread"));
        assert!(md.contains("TCB object became bound during creation"));
        assert!(md.contains("scheduler::delete_thread(thread_idx, None)"));
        // fault_handler re-resolves at use (stale ≡ no-handler).
        let ir = flat(&read_anchor("kernel/src/arch/x86_64/interrupts.rs"));
        assert!(ir.contains("with_endpoint_mut(&fault_handler"));
        assert!(ir.contains("\"fault_handlercapdead\""));
    }

    // ── unsafe census ───────────────────────────────────────────────

    #[test]
    fn unsafe_census_in_scope() {
        // tcb.rs and placement.rs carry zero unsafe.
        let tcb = read_anchor(TCB_RS);
        assert!(
            !tcb.contains("unsafe"),
            "unsafe appeared in tcb.rs — census drifted"
        );
        let pl = read_anchor(PLACEMENT_RS);
        assert!(
            !pl.contains("unsafe"),
            "unsafe appeared in placement.rs — census drifted"
        );
        // loader: 4 unsafe sites (boot pointer ops + telemetry read).
        let ld = read_anchor(LOADER_RS);
        let count = ld.matches("unsafe").count();
        assert_eq!(count, 4, "loader unsafe census drifted: {count}");
        // scheduler.rs: the registered unsafe families.
        let sched = flat(&read_anchor(SCHED_RS));
        for needle in [
            "KERNEL_STACKS[idx].bytes.as_ptr()",
            "send_preemption_ipi(",
            "crate::arch::x86_64::context::fpu_save(&mutentry.tcb.fpu_state);",
            "LAST_SWITCHED_OUT[cpu]",
            "IA32_GS_BASE",
            "\"cli\"",
            "\"sti\"",
        ] {
            assert!(sched.contains(needle), "unsafe census needle {needle} gone");
        }
        // the active_vcpu &'static escape — the one non-asm unsafe.
        assert!(sched.contains("&*(&entry.tcb.active_vcpuas*const_)"));
    }

    // ── door enumeration ────────────────────────────────────────────

    #[test]
    fn tcb_family_door_enumeration() {
        let md = read_anchor(SYSCALL_MOD_RS);
        for arm in [
            "SYS_TCB_CREATE => {",
            "SYS_PROCESS_EXIT => {",
            "SYS_TCB_DELETE => {",
            "SYS_TCB_BIND_CURRENT => {",
            "SYS_TCB_BIND_THREAD => {",
            "SYS_TCB_SET_PRIORITY => {",
            "SYS_TCB_SUSPEND => {",
            "SYS_TCB_RESUME => {",
            "SYS_TCB_CONFIGURE => {",
            "SYS_TCB_START => {",
            "SYS_TCB_SET_FAULT_HANDLER => {",
            "SYS_TCB_FAULT_GET_SNAPSHOT => {",
            "SYS_TCB_FAULT_REPLY => {",
            "SYS_TCB_MIGRATE => {",
            "SYS_SET_AFFINITY => {",
            "SYS_THREAD_ID => {",
            "SYS_THREAD_ARG0 => {",
        ] {
            assert!(md.contains(arm), "door arm {arm} missing");
        }
        // the bound-door probe chain is uniform.
        // Re-aim (a-tcb-corr): the root handle now takes the probed
        // incarnation witness.
        for needle in [
            "lookup_typed_cptr(frame.rdi, CapType::Tcb, CapRights::WRITE)",
            "bound_tcb_thread_idx(&tcb_cap)",
            "thread_cspace_root_handle(target_idx, Some(target_gen))",
            "ensure_tcb_target_isolation(caller_root, target_root",
        ] {
            assert!(md.contains(needle), "bound-door chain {needle} changed");
        }
    }

    // ── ledger row at END + sidecar + README tally ──────────────────

    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let tracker = read_anchor(TRACKER);
        // NB: `## U-ledger` appears verbatim inside later rows' prose
        // (e.g. audit-mem-1's "the row lands in `## U-ledger`") — split
        // on the heading-at-line-start only.
        let ledger = tracker
            .split("\n## U-ledger")
            .nth(1)
            .expect("U-ledger section");
        let row_start = ledger
            .find("| audit-tcb-1 |")
            .expect("| audit-tcb-1 | row");
        let tail = &ledger[row_start..];
        // Re-aim (a-tcb-corr): corrective lanes append their own rows
        // after the audit row — only whitelisted lane prefixes may
        // follow (| a- covers the a-* corrective family).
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
                    line.starts_with("| lo-") || line.starts_with("| G") ||
                    line.starts_with("| cap-") || line.starts_with("| G") ||
                    line.starts_with("| i") || line.starts_with("| G") ||
                    line.starts_with("| u") || line.starts_with("| G") ||
                    line.starts_with("| U") || line.starts_with("| G") ||
                    line.starts_with("| contrib") || line.starts_with("| G") ||
                    line.starts_with("| sch") || line.starts_with("| G") ||
                    line.starts_with("| corr") || line.starts_with("| G") ||
                    line.starts_with("| mem-") || line.starts_with("| G") ||
                    line.starts_with("| virt-") || line.starts_with("| G") ||
                    line.starts_with("| arch-") || line.starts_with("| G") ||
                    line.starts_with("| boot-") || line.starts_with("| G") ||
                    line.starts_with("| comp-") || line.starts_with("| G") ||
                    line.starts_with("| sys") || line.starts_with("| G") ||
                    line.starts_with("| vmm-") || line.starts_with("| G") ||
                    line.starts_with("| cnode-") || line.starts_with("| G") ||
                    line.starts_with("| tcb-") || line.starts_with("| G") ||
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
                    "ledger row after | audit-tcb-1 | not whitelisted: {line}"
    );
            }
        }
        // the row carries the convention fields.
        let row_end = tail.find('\n').unwrap_or(tail.len());
        let row = &tail[..row_end];
        for needle in [
            "audit/tcb-1",
            "audit tcb-1:",
            "AUDIT-REPORT-TCB-1.md",
            "r_tcb_audit1",
            "audit-tcb-1.cmd.txt",
            "findings-filed",
            "0c/3M/4m/0n",
            "144,763",
        ] {
            assert!(row.contains(needle), "ledger row missing {needle}");
        }
        // the report + pins + tally markers exist where the row says.
        assert!(anchor_path(REPORT_MD).exists());
        assert!(anchor_path(SIDECAR).exists());
        let sidecar = read_anchor(SIDECAR);
        for needle in ["GATES", "PINS", "audit tcb-1"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    #[test]
    fn readme_tally_row_present() {
        let readme = read_anchor(README_MD);
        assert!(
            readme.contains("findings-filed` 26"),
            // re-aimed (architect merge): audit-pci-1 row 25 landed
            // Re-aim (audit-evid-1): the evidence-layer audit row 26 landed.
            "audit tally drifted"
        );
        assert!(readme.contains("AUDIT-REPORT-TCB-1.md"));
        // the row: | 19 | report | date | surface | verdict | counts | majors |
        let row_start = readme
            .find("AUDIT-REPORT-TCB-1.md")
            .expect("tally row");
        let line_start = readme[..row_start]
            .rfind('\n')
            .map(|i| i + 1)
            .unwrap_or(0);
        let line_end = readme[row_start..]
            .find('\n')
            .map(|i| row_start + i)
            .unwrap_or(readme.len());
        let row = &readme[line_start..line_end];
        assert!(row.contains("| 19 |"), "row number cell");
        assert!(row.contains("findings-filed"), "verdict cell");
        assert!(row.contains("0c/3M/4m/0n"), "counts cell");
    }
}
// Re-aim (u34)
// Re-aim (u35)
