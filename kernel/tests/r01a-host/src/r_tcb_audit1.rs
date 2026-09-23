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

    #[test]
    fn dying_write_census_exactly_five() {
        let sched = read_anchor(SCHED_RS);
        // exactly five production `entry.tcb.dying =` writes.
        let needle = "entry.tcb.dying = ";
        let mut count = 0usize;
        let mut rest = sched.as_str();
        while let Some(p) = rest.find(needle) {
            count += 1;
            rest = &rest[p + needle.len()..];
        }
        assert_eq!(count, 5, "dying write census drifted: {count}");
        // the delete mark + the exit mark.
        assert!(sched.contains("was_dying = entry.tcb.dying;"));
        let f = flat(&sched);
        // the three conditional restores share the committed-flag shape.
        let shape = "entry.tcb.dying=was_dying||pending_exit_committed(thread_idx);";
        let mut restores = 0usize;
        let mut rest2 = f.as_str();
        while let Some(p) = rest2.find(shape) {
            restores += 1;
            rest2 = &rest2[p + shape.len()..];
        }
        assert_eq!(restores, 3, "conditional-restore census drifted: {restores}");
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

    #[test]
    fn f_tcb_1_1_drain_tuple_omits_slot_generation() {
        let sched = read_anchor(SCHED_RS);
        let f = flat(&sched);
        // the drain revalidation tuple stands as censused.
        for needle in [
            "entry.tcb.assigned_cpu==message.source_cpuasu8",
            "entry.tcb.state==ThreadState::Ready",
            "entry.tcb.is_migrating",
            "entry.tcb.migration_sequence==message.sequence",
            "message.destination_cpu==cpu",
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
        // the tuple carries no slot-generation check today — the finding's
        // anchor is the ABSENCE of `entry.tcb.generation` near the drain.
        let drain_start = f.find("fndrain_push_mailbox").expect("drain fn");
        let drain_end = f[drain_start..]
            .find("fnremove_from_ready_queues_inner")
            .expect("drain end");
        let drain = &f[drain_start..drain_start + drain_end];
        assert!(
            !drain.contains("entry.tcb.generation"),
            "drain gained a slot-generation check — update F-TCB-1-1"
        );
        // begin_remote_migration's is_migrating refuse + counter bump.
        for needle in [
            "ifentry.tcb.is_migrating{returnErr(\"threadisalreadymigrating\");}",
            "entry.tcb.migration_sequence=message.sequence;",
            "entry.tcb.migration_destination=Some(target_cpuasu8);",
        ] {
            assert!(f.contains(needle), "begin_remote_migration {needle} changed");
        }
        // delete's gate list: switch_out_pending/current/active_vcpu present,
        // is_migrating absent.
        let del_start = f.find("pubfndelete_thread").expect("delete fn");
        let del = &f[del_start..del_start + 12000];
        assert!(del.contains("entry.tcb.switch_out_pending.is_some()"));
        assert!(del.contains("q.current==Some(thread_idx)"));
        assert!(del.contains("entry.tcb.active_vcpu.load(Ordering::Acquire)!=0"));
        assert!(
            !del.contains("is_migrating"),
            "delete gained an is_migrating gate — update F-TCB-1-1"
        );
        // placement message shape: sequence = (tcb_id << 32) | local_seq.
        let pl = flat(&read_anchor(PLACEMENT_RS));
        assert!(pl.contains("checksum"));
    }

    // ── F-TCB-1-2: configure forces Inactive from every non-Running state

    #[test]
    fn f_tcb_1_2_configure_clobbers_state_to_inactive() {
        let sched = read_anchor(SCHED_RS);
        let f = flat(&sched);
        let cfg_start = f
            .find("pubfnconfigure_user_thread")
            .expect("configure fn");
        let cfg = &f[cfg_start..cfg_start + 6000];
        // only `Running` is refused; the clobber is unconditional.
        assert!(cfg.contains(
            "ifentry_slot.tcb.state==ThreadState::Running{returnErr(\"cannotconfigurerunningthread\");}"
        ));
        assert!(cfg.contains("entry_slot.tcb.state=ThreadState::Inactive;"));
        // the Inactive write sits before the drop — no other state arm.
        assert!(
            !cfg.contains("ThreadState::Ready=>"),
            "configure gained a Ready arm — re-check F-TCB-1-2"
        );
        // the CONFIGURE door arm exists and performs no state gate of its own.
        let md = read_anchor(SYSCALL_MOD_RS);
        assert!(md.contains("SYS_TCB_CONFIGURE => {"));
        // pick_next_inner's runnable tuple — the orphan's skip mechanism.
        assert!(f.contains(
            "entry.tcb.state==ThreadState::Ready&&!entry.tcb.is_migrating,"
        ));
    }

    // ── F-TCB-1-3: no `dying` gate on re-admission paths ──────────────

    #[test]
    fn f_tcb_1_3_readmission_paths_lack_dying_gate() {
        let sched = read_anchor(SCHED_RS);
        let f = flat(&sched);
        // start_thread: admits Inactive/Suspended, no dying read.
        let st_start = f.find("pubfnstart_thread").expect("start_thread");
        let st = &f[st_start..st_start + 4000];
        assert!(st.contains(
            "ifentry.tcb.state!=ThreadState::Inactive&&entry.tcb.state!=ThreadState::Suspended{returnErr(\"threadisalreadystarted/active\");}"
        ));
        assert!(st.contains("entry.tcb.state=ThreadState::Ready;"));
        assert!(
            !st.contains("dying"),
            "start_thread gained a dying gate — update F-TCB-1-3"
        );
        // resume_thread: Suspended -> Ready + push, no dying read.
        let rs_start = f.find("pubfnresume_thread").expect("resume_thread");
        let rs = &f[rs_start..rs_start + 4000];
        assert!(rs.contains(
            "ifentry.tcb.state!=ThreadState::Suspended{returnErr(\"threadisnotsuspended\");}"
        ));
        assert!(
            !rs.contains("dying"),
            "resume_thread gained a dying gate — update F-TCB-1-3"
        );
        // unblock_thread: BlockedOn* -> Ready + push, no dying read.
        let ub_start = f.find("pubfnunblock_thread").expect("unblock_thread");
        let ub = &f[ub_start..ub_start + 5000];
        assert!(ub.contains("entry.tcb.state=ThreadState::Ready;"));
        assert!(ub.contains("push_ready_back_inner(&mutq,pri,thread_idx);"));
        assert!(
            !ub.contains("dying"),
            "unblock_thread gained a dying gate — update F-TCB-1-3"
        );
        // pick_next_inner's tuple carries no `!dying` conjunct.
        let pk_start = f.find("fnpick_next_inner").expect("pick_next");
        let pk = &f[pk_start..pk_start + 2000];
        assert!(pk.contains(
            "entry.tcb.state==ThreadState::Ready&&!entry.tcb.is_migrating,"
        ));
        assert!(
            !pk.contains("dying"),
            "pick_next_inner gained a dying gate — update F-TCB-1-3"
        );
        // the reaper's order: destroy_vspace BEFORE delete_thread.
        let reap_start = f.find("fnreap_exited_thread").expect("reaper");
        let reap = &f[reap_start..reap_start + 4000];
        let dpos = reap
            .find("destroy_vspace(vspace,vspace_gen)")
            .expect("destroy call");
        let lpos = reap
            .find("delete_thread(thread_idx)")
            .expect("delete call");
        assert!(dpos < lpos, "reaper ordering changed");
        // the exit path: mark+commit then block_current(Inactive).
        let md = read_anchor(SYSCALL_MOD_RS);
        assert!(md.contains("mark_dying_commit_pending_exit(self_idx);"));
        assert!(md.contains("block_current(ThreadState::Inactive);"));
    }

    // ── F-TCB-1-4: occupancy-only idx probes ──────────────────────────

    #[test]
    fn f_tcb_1_4_idx_probes_are_occupancy_only() {
        let hp = flat(&read_anchor(HELPERS_RS));
        // bound_tcb_thread_idx: Some(occupancy) is the entire identity check.
        assert!(hp.contains("fnbound_tcb_thread_idx"));
        assert!(hp.contains(
            "ifscheduler::with_tcb_mut(idx,|_|()).is_some(){Ok(idx)}else{Err(\"TCBobjectboundthreadnolongerexists\")}"
        ));
        let sched = flat(&read_anchor(SCHED_RS));
        // thread_idx_by_tid returns a bare idx — no generation witness.
        assert!(sched.contains("pubfnthread_idx_by_tid(tid:u64)->Option<usize>"));
        assert!(sched.contains(
            "ifentry.tcb.tid==tid&&entry.tcb.tid!=Tcb::PLACEHOLDER_TID{returnSome(idx);}"
        ));
        // SYS_TCB_MIGRATE consumes the bare idx with no in-hold re-verify.
        let md = read_anchor(SYSCALL_MOD_RS);
        assert!(md.contains("SYS_TCB_MIGRATE => {"));
        assert!(md.contains("thread_idx_by_tid(target_tid)"));
        // the sweep's unbind is idx-keyed (over-clears a fresh same-idx bind).
        let sp = flat(&read_anchor(SPACE_RS));
        assert!(sp.contains(
            "iftcb.bound_thread_idx()==Some(expected_idx){tcb.unbind_thread();}"
        ));
        // BIND_THREAD's in-hold tid re-verify — the model the probes lack.
        assert!(md.contains("SYS_TCB_BIND_THREAD => {"));
    }

    // ── F-TCB-1-5: racing delete releases the committed exit record ───

    #[test]
    fn f_tcb_1_5_release_pending_exit_is_commit_agnostic() {
        let sched = read_anchor(SCHED_RS);
        let f = flat(&sched);
        // release_pending_exit clears the slot unconditionally — no commit consult.
        assert!(f.contains("pubfnrelease_pending_exit(thread_idx:usize)"));
        assert!(f.contains(
            "*slot=(usize::MAX,crate::mm::address::PhysAddr::ZERO,0,false);"
        ));
        // delete calls it on the erase path.
        let del_start = f.find("pubfndelete_thread").expect("delete fn");
        let del = &f[del_start..del_start + 14000];
        assert!(del.contains("release_pending_exit(thread_idx);"));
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

    #[test]
    fn f_tcb_1_7_migrate_never_consults_affinity_mask() {
        let sched = read_anchor(SCHED_RS);
        let f = flat(&sched);
        // migrate_thread_core: the whole body — no affinity_mask read.
        // Bound the slice at the following fn's doc comment so the
        // window cannot bleed into request_current_thread_migration.
        let mg_start = f.find("pubfnmigrate_thread_core").expect("migrate fn");
        let rq_start = f
            .find("pubfnrequest_current_thread_migration")
            .expect("request fn");
        let mg = &f[mg_start..rq_start];
        assert!(
            !mg.contains("affinity_mask"),
            "migrate_thread_core gained an affinity consult — update F-TCB-1-7"
        );
        // drain: no affinity consult (bounded at the next fn).
        let dr_start = f.find("fndrain_push_mailbox").expect("drain fn");
        let dr_end = f[dr_start..]
            .find("fnremove_from_ready_queues_inner")
            .expect("drain end");
        let dr = &f[dr_start..dr_start + dr_end];
        assert!(
            !dr.contains("affinity_mask"),
            "drain gained an affinity consult — update F-TCB-1-7"
        );
        // request_current_thread_migration DOES enforce the mask — the
        // two doors disagree, which is the finding.
        let rq = &f[rq_start..rq_start + 3000];
        let rq = &f[rq_start..rq_start + 3000];
        assert!(rq.contains("affinity_mask&(1u64<<target_cpu)==0"));
        // the steal path consults the mask — the placement/filter divergence.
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
        let md = read_anchor(SYSCALL_MOD_RS);
        assert!(md.contains("TCB object already bound to a thread"));
        assert!(md.contains("TCB object became bound during creation"));
        assert!(md.contains("scheduler::delete_thread(thread_idx)"));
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
        for needle in [
            "lookup_typed_cptr(frame.rdi, CapType::Tcb, CapRights::WRITE)",
            "bound_tcb_thread_idx(&tcb_cap)",
            "thread_cspace_root_handle(target_idx)",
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
        // the row must be the LAST table row (nothing but whitespace
        // and non-row content may follow).
        for line in tail.lines().skip(1) {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            assert!(
                !line.starts_with('|'),
                "a table row follows | audit-tcb-1 | — it must be END: {line}"
            );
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
        assert!(readme.contains("findings-filed` 19"));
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
