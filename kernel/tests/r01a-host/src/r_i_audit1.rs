//! Lane `audit/init-1` (audit-init-1): the third external adversarial
//! audit cycle — init/loader spawn-lifecycle surface (spawn authority,
//! the 4-band SpawnPool, the KILL lattice + reaper + liveness probes,
//! the TCB `initial_rdi` handoff, door/anchor lifecycle, caller-class
//! gate), conventions replicated from the phase-39.2 + assist cycles.
//! The pins are the structural cells the report's `findings-filed`
//! verdict stands on. Audit lanes fix nothing outside their own pins
//! file.
//!
//! What the pins prove without booting:
//!
//!   * the report exists at `docs/audits/AUDIT-REPORT-INIT-TRACK-1.md`,
//!     names the audited tree `9fd94ac0`, covers all six commissioned
//!     surfaces with a verdict, and carries every required section;
//!   * all six findings carry the entry fields (surface, stream,
//!     reach, bound analysis, severity + trigger sketch, owner
//!     suggestion) plus `Audit lane does not fix`;
//!   * every load-bearing anchor re-derives at HEAD by content search —
//!     the single-object unbind, the probe retype ordering, the
//!     lowest-first index recycle, the REVOKE-always mint rights, the
//!     tid-class gate, the ELF stage bounds, the DDENV/stack hygiene;
//!   * the U-corr2 corrective mechanisms are still present at anchor
//!     (the audit's verify-the-fixes-hold obligation);
//!   * the A-I1-1 defect shape reproduces host-side (first-hit unbind ×
//!     probe-retype ordering × lowest-first recycle → stale band TCB →
//!     false-live reap + wrong-thread delete);
//!   * the `| audit-init-1 |` row is the last row of `## U-ledger` and
//!     the sidecar exists at the convention path.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audits/AUDIT-REPORT-INIT-TRACK-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-init-1.cmd.txt";
    const SPAWN_DOOR: &str = "init/src/spawn_door.rs";
    const SPAWN_POOL: &str = "init/src/loader/spawn_pool.rs";
    const LOADER: &str = "init/src/loader.rs";
    const PROC_TABLE: &str = "init/src/proc_table.rs";
    const TAR: &str = "init/src/tar.rs";
    const REGISTRY: &str = "registry/src/main.rs";
    const RUNTIME: &str = "init/src/runtime.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const SYSCALL_HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const SCHEDULER: &str = "kernel/src/sched/scheduler.rs";
    const TCB_RS: &str = "kernel/src/sched/tcb.rs";
    const CAP_SPACE: &str = "kernel/src/cap/space.rs";
    const CAPABILITY: &str = "kernel/src/cap/capability.rs";
    const UNTYPED: &str = "kernel/src/cap/untyped.rs";
    const VFS_SERVER: &str = "vfs_server/src/main.rs";
    const TMPFS: &str = "tmpfs/src/main.rs";
    const PMPROBE: &str = "user/pmprobe/src/main.rs";
    const SPAWN_CONTRACT: &str = "shared/src/spawn_contract.rs";
    const DDENV: &str = "shared/src/ddenv.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn u_ledger() -> String {
        read_anchor(TRACK_U)
            .split("## U-ledger")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    /// The report exists at the convention path, names the audited
    /// tree, covers every commissioned surface with a verdict, and
    /// carries the mandated sections (surfaces table, findings,
    /// coverage matrix, gaps, recommendations).
    #[test]
    fn report_present_with_surface_rows_sections_and_verdict() {
        let report = read_anchor(REPORT_MD);
        for needle in [
            "9fd94ac0",
            "findings-filed",
            "## A. Surfaces table",
            "## C. Coverage matrix",
            "## E. Findings summary",
            "## F. Context register",
            "## G. Gaps",
            "## H. Recommendations",
            "init/src/spawn_door.rs",
            "init/src/loader/spawn_pool.rs",
            "init/src/loader.rs",
            "registry/src/main.rs",
            "kernel/src/cap/space.rs",
            "kernel/src/sched/scheduler.rs",
            "#### A-I1-1",
            "#### A-I1-2",
            "#### A-I1-3",
            "#### A-I1-4",
            "#### A-I1-5",
            "#### A-I1-6",
            "0c/1M/2m/3n",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
        for v in ["CONFORMANT", "findings-filed"] {
            assert!(report.contains(v), "no verdict token {v}");
        }
    }

    /// Every finding entry carries the full field block — surface,
    /// stream, reach, bound analysis, severity + trigger sketch, owner
    /// suggestion — plus the audit-lane disclaimer.
    #[test]
    fn findings_carry_all_fields() {
        let report = read_anchor(REPORT_MD);
        for fid in [
            "A-I1-1", "A-I1-2", "A-I1-3", "A-I1-4", "A-I1-5", "A-I1-6",
        ] {
            let start = report
                .find(&format!("#### {fid}"))
                .unwrap_or_else(|| panic!("report missing finding {fid}"));
            let body = &report[start..];
            let end = body.find("\n#### ").map(|e| start + e).unwrap_or(
                body.find("\n## C.").map(|e| start + e).unwrap_or(report.len()),
            );
            let entry = &report[start..end.min(report.len())];
            for field in [
                "**surface:**",
                "**stream:**",
                "**reach:**",
                "**bound analysis:**",
                "**severity + trigger sketch:**",
                "**owner suggestion:**",
                "Audit lane does not fix",
            ] {
                assert!(
                    entry.contains(field),
                    "finding {fid} missing field `{field}`"
                );
            }
        }
    }

    /// A-I1-1's load-bearing anchors re-derive at HEAD — the whole
    /// mechanism chain: the first-hit-only unbind on the death path,
    /// the second-binding creators (the corrective's probes), the
    /// lowest-first index recycle, the probe/delete consumers, and the
    /// REVOKE-always mint rule that lets init's caps cross roots.
    #[test]
    fn a_i1_1_stale_binding_chain_rederives_at_head() {
        let space = flat(&read_anchor(CAP_SPACE));
        // The binding is a single Option on the object — multiple TCB
        // objects may each hold a binding to the same thread index.
        for needle in [
            "bound_thread_idx:Option<usize>",
            "fnbind_thread(&mutself,idx:usize)",
            "fnunbind_thread(&mutself)",
            "fntcb_object_bound_to_thread(thread_idx:usize)",
            "Some(Some(thread_idx))",
            "fnunbind_tcb_object_if_bound_to(object_ref:u64,expected_idx:usize)",
        ] {
            assert!(space.contains(needle), "cap/space.rs lost `{needle}`");
        }
        // The first-hit find: returns exactly one object.
        assert!(
            space.contains(".find(") && space.contains("(i+1)asu64"),
            "tcb_object_bound_to_thread lost the first-hit find"
        );
        let sched = flat(&read_anchor(SCHEDULER));
        for needle in [
            "fndelete_thread(",
            "tcb_object_bound_to_thread(thread_idx)",
            "unbind_tcb_object_if_bound_to",
            "fnreap_exited_thread(",
            "fnalloc_slot()",
            "foriin4..MAX_THREADS",
            "slot.is_none()",
        ] {
            assert!(sched.contains(needle), "scheduler.rs lost `{needle}`");
        }
        // The binding creators + the gate that makes REVOKE-bearing caps
        // cross-root.
        let sc = flat(&read_anchor(SYSCALL));
        for needle in [
            "SYS_TCB_BIND_THREAD=>",
            "thread_idx_by_tid(frame.rsi)",
            "TCBobjectalreadybound;REVOKErightrequiredtorebind",
            "tcb_obj.bind_thread(target_idx)",
            "set_thread_priority(target_idx,priority)",
            "SYS_TCB_DELETE=>",
            "bound_tcb_thread_idx(&tcb_cap)",
            "SYS_TCB_CREATE=>",
            "tcb_obj.bind_thread(thread_idx)",
        ] {
            assert!(sc.contains(needle), "syscall/mod.rs lost `{needle}`");
        }
        let helpers = flat(&read_anchor(SYSCALL_HELPERS));
        for needle in [
            "fnensure_tcb_target_isolation(",
            "caller_root==target_root||tcb_cap.has_right(CapRights::REVOKE)",
            "fnbound_tcb_thread_idx(",
            "TCBobjectboundthreadnolongerexists",
        ] {
            assert!(helpers.contains(needle), "syscall/helpers.rs lost `{needle}`");
        }
        let cap = flat(&read_anchor(CAPABILITY));
        assert!(
            cap.contains("family.0&CapRights::REVOKE.0"),
            "created_cap_rights dropped the always-REVOKE arm"
        );
        // The consumers on the door side.
        let door = flat(&read_anchor(SPAWN_DOOR));
        for needle in [
            "tcb_set_priority(band.tcb_slot,SPAWNED_DOMAIN_PRIORITY)",
            "tcb_delete(band.tcb_slot)",
            "tcb_bind_thread(SPAWN_DOOR_PROBE_TCB_SLOT,bound_tid)",
            "fnreap_dead_bands(",
            "fnreap_dead_band(",
            "fnop_kill(",
        ] {
            assert!(door.contains(needle), "spawn_door.rs lost `{needle}`");
        }
        // The provider sweep's probe-bind on session holders.
        let vfs = flat(&read_anchor(VFS_SERVER));
        for needle in [
            "DOMAIN_SERVICE_PROBE_TCB_SLOT",
            "tcb_bind_thread(",
            "sess.bound_tid(idx)",
        ] {
            assert!(vfs.contains(needle), "vfs_server lost `{needle}`");
        }
        let tmpfs = flat(&read_anchor(TMPFS));
        assert!(
            tmpfs.contains("DOMAIN_SERVICE_PROBE_TCB_SLOT")
                && tmpfs.contains("tcb_bind_thread("),
            "tmpfs lost the probe sweep"
        );
    }

    /// A-I1-1's defect shape reproduced host-side: a tcbs registry where
    /// a probe TCB (low object ref — retyped before any RUN) and a band
    /// TCB (high object ref — retyped at RUN) both bind one thread index;
    /// `delete_thread` clears the first-found only; the index then
    /// recycles lowest-first; the stale band binding resolves the
    /// recycled live thread → the reap reads live (wedge) and the kill
    /// deletes the innocent thread (wrong victim, ACK'd as the stale pid).
    #[test]
    fn a_i1_1_stale_binding_host_reproducer() {
        // Model the kernel's actual semantics, struct for struct.
        struct TcbObject {
            bound_thread_idx: Option<usize>,
        }
        // Registry slot index == object_ref - 1 (space.rs alloc order).
        let mut tcbs: Vec<TcbObject> = (0..8).map(|_| TcbObject {
            bound_thread_idx: None,
        }).collect();
        let tcb_object_bound_to_thread = |tcbs: &Vec<TcbObject>, idx: usize| {
            tcbs.iter()
                .enumerate()
                .find(|(_, t)| t.bound_thread_idx == Some(idx))
                .map(|(i, _)| i + 1)
        };
        // Boot order: probe TCB retyped before RUNs (obj 2); band TCB
        // retyped at RUN (obj 6).
        const PROBE: usize = 2;
        const BAND: usize = 6;
        const CHILD_IDX: usize = 20;
        tcbs[BAND - 1].bound_thread_idx = Some(CHILD_IDX); // SYS_TCB_CREATE's bind
        tcbs[PROBE - 1].bound_thread_idx = Some(CHILD_IDX); // a probe's live-holder bind
        // delete_thread's shape: capture first-found, free, unbind it.
        let victim = tcb_object_bound_to_thread(&tcbs, CHILD_IDX)
            .expect("a bound object must exist");
        assert_eq!(victim, PROBE, "first-found is the probe, not the band");
        tcbs[victim - 1].bound_thread_idx = None; // the scoped unbind
        // The band TCB stays bound to the freed index — the defect.
        assert_eq!(tcbs[BAND - 1].bound_thread_idx, Some(CHILD_IDX));
        // alloc_slot recycles lowest-first: CHILD_IDX is free → the next
        // spawn lands on it.
        let mut threads: [Option<u64>; 64] = [None; 64];
        let alloc_slot = |threads: &[Option<u64>; 64]| {
            (4..64).find(|&i| threads[i].is_none())
        };
        threads[4] = Some(1); // occupied low slot
        assert_eq!(alloc_slot(&threads), Some(5));
        // Child dies → CHILD_IDX freed → recycled by the next spawn.
        threads[CHILD_IDX] = Some(7); // the innocent recycled thread
        // Sweep probe: bound_tcb_thread_idx resolves idx→live thread.
        let stale = tcbs[BAND - 1].bound_thread_idx.unwrap();
        let probe_ok = threads[stale].is_some();
        assert!(probe_ok, "stale binding resolves the recycled live thread — wedge");
        // op_kill's tcb_delete resolves the same stale idx → wrong victim.
        let delete_target = stale;
        assert_eq!(
            threads[delete_target],
            Some(7),
            "tcb_delete lands on the recycled thread, not the dead child"
        );
        // Control: with only ONE binding the U10 fix is complete.
        tcbs[BAND - 1].bound_thread_idx = None;
        assert!(tcb_object_bound_to_thread(&tcbs, CHILD_IDX).is_none());
    }

    /// The U-corr2 corrective mechanisms verified at anchor — the
    /// audit's verify-the-fixes-hold obligation: dead-epoch reclaim via
    /// probe, provider sessions-full sweeps, and the tid-class gate.
    #[test]
    fn u_corr2_correctives_hold_at_anchor() {
        let door = flat(&read_anchor(SPAWN_DOOR));
        for needle in [
            // M-U2-1: HELLO-collision probe → dead → epoch reclaimed.
            "bound_tid!=0",
            "probe_tcb_armed",
            "tcb_bind_thread(SPAWN_DOOR_PROBE_TCB_SLOT,bound_tid)==u64::MAX",
            "pmepochreclaimeddead-tid",
            // M-U2-3: the tid-class gate.
            "pool.tid_is_spawned(sender)",
            "SPAWN_ERR_FORBIDDEN",
            "pool.record_tid(index,spawn_tid)",
            "letsender=out.sender_tid",
        ] {
            assert!(door.contains(needle), "spawn_door lost `{needle}`");
        }
        // M-U2-2: the provider admission sweep.
        let vfs = flat(&read_anchor(VFS_SERVER));
        for needle in ["sess.bound_tid(idx)", "tcb_bind_thread(", "sess.release(idx)"] {
            assert!(vfs.contains(needle), "vfs sweep lost `{needle}`");
        }
        // sender_tid is kernel-authored at commit — never a wire word.
        let sc = flat(&read_anchor(SYSCALL));
        assert!(
            sc.contains("sender_tid=tcb.tid"),
            "the kernel-side sender_tid write is gone"
        );
        // tids are monotonic — a dead tid never resolves to a new thread.
        let tcb = flat(&read_anchor(TCB_RS));
        for needle in ["NEXT_TID.fetch_add(1", "PLACEHOLDER_TID:u64=0"] {
            assert!(tcb.contains(needle), "tcb.rs lost `{needle}`");
        }
        // The gate's in-tree evidence program still calls the door.
        let probe = flat(&read_anchor(PMPROBE));
        for needle in ["lookup_service(REG,\"pm\"", "SPAWN_OP_RUN", "SPAWN_OP_KILL", "SPAWN_OP_BUDGET"] {
            assert!(probe.contains(needle), "pmprobe lost `{needle}`");
        }
    }

    /// A-I1-2's anchors: the staged-ELF file-range defect — the copy
    /// bound is `p_offset + p_filesz`, never the member length; the only
    /// phdr validation is the header-offset bound in `elf_load_pages`.
    #[test]
    fn a_i1_2_elf_file_bounds_anchors() {
        let loader = flat(&read_anchor(LOADER));
        for needle in [
            "letfile_off_base=phdr.p_offset+(page_vaddr-phdr.p_vaddr)",
            "letcopy_file_end=phdr.p_offset+phdr.p_filesz",
            "iffile_pos<copy_file_end",
            "elf_data.as_ptr().add(file_posasusize)",
            "phdr_offset+size_of::<Elf64_Phdr>()>elf_data.len()",
            "fnelf_load_pages(",
            "fnelf_demand_pages(",
        ] {
            assert!(loader.contains(needle), "loader.rs lost `{needle}`");
        }
        // The bounded sibling: the agent-path staging loop already
        // clamps file reads against the member length — the idiom
        // exists in-file and was never applied to the spawn path.
        assert!(
            loader.contains("(file_offsetasusize)+(copy_sizeasusize)<=elf_data.len()"),
            "the agent-path file-range clamp is gone"
        );
        // The defect's load-bearing absence: no file-range bound on the
        // phdr fields anywhere in the staging or demand paths.
        for absent in [
            "copy_file_end>elf_data.len()",
            "p_offset+p_filesz>elf_data.len()",
            "file_pos<elf_data.len()",
            "file_pos>=elf_data.len()",
            "p_filesz>p_memsz",
        ] {
            assert!(
                !loader.contains(absent),
                "a file-range bound `{absent}` appeared — re-audit A-I1-2"
            );
        }
        // The tar member itself is length-bounded against the archive —
        // the OOB arm is inside the ELF, not the tar walk.
        let tar = flat(&read_anchor(TAR));
        assert!(
            tar.contains("data_start+size<=self.data.len()"),
            "tar member bound changed"
        );
    }

    /// A-I1-3's anchors: the stack stage maps frames with no
    /// initialization; the DDENV stage writes only `Ddenv`, never the
    /// page tail; retype is watermark-only — no zeroing anywhere.
    #[test]
    fn a_i1_3_uninitialized_stage_frames() {
        let loader = read_anchor(LOADER);
        // The ELF path DOES zero — the contrast that pins the gap.
        assert!(
            loader.contains("write_bytes(SCRATCH as *mut u8, 0, 4096)"),
            "the ELF-page zero pass is gone"
        );
        // The DDENV write is the struct only.
        assert!(
            loader.contains("write(SCRATCH as *mut Ddenv, env)"),
            "the DDENV struct write is gone"
        );
        // The stack-stage loop runs retype→vspace_map_frame with no
        // scratch pass: slice the region between the stack loop head
        // and the DDENV comment and assert no write_bytes inside it.
        let sd = loader
            .find("pub fn spawn_driver_domain(")
            .expect("spawn_driver_domain gone");
        let start = sd
            + loader[sd..]
                .find("for p in 0..stack_pages")
                .expect("stack staging loop gone");
        let end = loader[start..]
            .find("// 5.5. Declared memory grant")
            .map(|e| start + e)
            .expect("grant section marker gone");
        let stack_leg = &loader[start..end];
        assert!(
            stack_leg.contains("retype_frame_4k_into(stage)")
                && stack_leg.contains("vspace_map_frame("),
            "stack stage lost its map leg"
        );
        assert!(
            !stack_leg.contains("write_bytes") && !stack_leg.contains("write_zero"),
            "a stack zero pass appeared — re-audit A-I1-3"
        );
        // Retype is watermark arithmetic, never a zero pass.
        let ut = flat(&read_anchor(UNTYPED));
        assert!(
            ut.contains("self.watermark=aligned_watermark+total_size"),
            "untyped watermark arithmetic changed"
        );
        assert!(
            !ut.contains("write_bytes") && !ut.contains("fill(0"),
            "retype gained zeroing — re-audit A-I1-3"
        );
        // The stage frames carve the bootstrap untyped.
        let rt = flat(&read_anchor(RUNTIME));
        assert!(
            rt.contains("fnretype_frame_4k_into(dest_cptr:u64)->u64{retype_frame_4k_from_into(CPTR_BOOTSTRAP_UNTYPED,dest_cptr)"),
            "stage frames no longer carve the bootstrap untyped"
        );
    }

    /// A-I1-4's anchors: every liveness probe writes — the bind applies
    /// the probing object's stored priority to the target, and the band
    /// sweep's set_priority writes the door's constant onto live bands.
    #[test]
    fn a_i1_4_probe_priority_write_anchors() {
        let sc = flat(&read_anchor(SYSCALL));
        // SYS_TCB_BIND_THREAD success path: bind, read the binding
        // object's stored priority, apply it to the target.
        assert!(
            sc.contains("tcb_obj.bind_thread(target_idx)")
                && sc.contains("Ok(tcb_obj.priority())")
                && sc.contains("set_thread_priority(target_idx,priority)"),
            "the bind's priority-apply is gone — re-audit A-I1-4"
        );
        // SYS_TCB_SET_PRIORITY resolves the bound index and applies.
        assert!(
            sc.contains("SYS_TCB_SET_PRIORITY=>")
                && sc.contains("scheduler::set_thread_priority(target_idx,new_priority)"),
            "the set-priority apply arm is gone"
        );
        // The door's probe writes SPAWNED_DOMAIN_PRIORITY on live bands.
        let door = flat(&read_anchor(SPAWN_DOOR));
        assert!(
            door.contains("tcb_set_priority(band.tcb_slot,SPAWNED_DOMAIN_PRIORITY)"),
            "the band sweep's priority write is gone"
        );
        // The retype default the no-op claim leans on.
        let space = flat(&read_anchor(CAP_SPACE));
        assert!(
            space.contains("priority:128"),
            "the retype priority default changed — the probe no-op claim needs re-audit"
        );
    }

    /// A-I1-5's anchors: the registry's LOOKUP reply mints ALL-rights
    /// endpoint copies to every caller while REGISTER is badge-gated —
    /// and the kernel's EP rights gates put READ on the recv side.
    #[test]
    fn a_i1_5_registry_lookup_mint_rights() {
        let reg = flat(&read_anchor(REGISTRY));
        for needle in [
            "ifout.badge!=0{status=5",
            "cap_type:CapType::Endpoint",
            "rights:CapRights::ALL",
            "badge:0",
        ] {
            assert!(reg.contains(needle), "registry lost `{needle}`");
        }
        // The kernel's EP right gates: send/call need WRITE, recv needs READ.
        let sc = flat(&read_anchor(SYSCALL));
        for needle in [
            "CapType::Endpoint,CapRights::READ",
            "CapType::Endpoint,CapRights::WRITE",
        ] {
            assert!(sc.contains(needle), "EP rights gate `{needle}` gone");
        }
        // The spawned program's lookup-scoped mint the audit cites.
        let loader = flat(&read_anchor(LOADER));
        for needle in [
            "DOMAIN_SERVICE_REGISTRY_SLOT",
            "DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE",
            "spec.registry_door",
        ] {
            assert!(loader.contains(needle), "registry_door mint lost `{needle}`");
        }
    }

    /// A-I1-6's anchors: the epoch lease is ungated on HELLO — bound on
    /// any ACK'd HELLO, released only on CLOSE or a proven-dead probe,
    /// busy for every foreign caller meanwhile.
    #[test]
    fn a_i1_6_epoch_lease_anchors() {
        let door = flat(&read_anchor(SPAWN_DOOR));
        for needle in [
            "sc::SPAWN_OP_HELLO=>",
            "bound_tid=sender",
            "bound_tid!=0&&bound_tid!=sender",
            "SPAWN_ERR_BUSY",
            "sc::SPAWN_OP_CLOSE=>",
            "bound_tid=0",
        ] {
            assert!(door.contains(needle), "epoch lease lost `{needle}`");
        }
        // The class gate does NOT cover HELLO — the lease stays open to
        // the spawned class (the gate arms only RUN|KILL|BUDGET).
        assert!(
            door.contains(
                "sc::SPAWN_OP_RUN|sc::SPAWN_OP_KILL|sc::SPAWN_OP_BUDGETifpool.tid_is_spawned(sender)"
            ),
            "the tid-class gate changed shape — re-audit A-I1-6"
        );
    }

    /// Surface-1 conformant anchors: spawn is init-only by construction —
    /// the spawned spec carries no untyped authority, the pm endpoint is
    /// never minted into a child, and the stage span is double-bounded.
    #[test]
    fn spawn_authority_conformant_anchors() {
        let door = flat(&read_anchor(SPAWN_DOOR));
        for needle in [
            "grant_untyped:false",
            "registry_door:true",
            "requests:&[]",
            "claim_span:SlotSpan::EMPTY",
            "retype_endpoint(SPAWN_DOOR_EP_SLOT)",
            "member[..5].copy_from_slice(b\"user-\")",
        ] {
            assert!(door.contains(needle), "spawn-authority anchor `{needle}` gone");
        }
        // The double stage bound: demand preflight + consumption abort.
        assert!(
            door.contains("demand+5>spawn_pool::SPAWNED_STAGE_SLOTS"),
            "the typed program-too-large bound is gone"
        );
        let loader_flat = flat(&read_anchor(LOADER));
        for needle in [
            "stage>=spec.stage_span.limit",
            "stage_demand_fits(spec.stage_span,stage_demand)",
        ] {
            assert!(loader_flat.contains(needle), "stage bound `{needle}` gone");
        }
        // SpawnPool geometry at the commissioned band territory.
        let pool = flat(&read_anchor(SPAWN_POOL));
        for needle in [
            "SPAWN_POOL_BASE:u64=3760",
            "MAX_SPAWNED_PROGRAMS:usize=4",
            "PROGRAM_BAND_STRIDE:u64=32",
            "SPAWN_POOL_LIMIT:u64=",
            "SPAWNED_STAGE_SLOTS:u64=29",
            "SPAWN_DOOR_PROBE_TCB_SLOT:u64=944",
            "fnprogram_band(",
            "fnband_index_of(",
            "fnacquire(",
            "fnrelease(",
            "fnrecord_tid(",
            "fntid_is_spawned(",
        ] {
            assert!(pool.contains(needle), "spawn_pool lost `{needle}`");
        }
    }

    /// TCB handoff anchors: `initial_rdi` and `arg0` are the same
    /// per-domain constant; the DDENV block is authored honest-empty for
    /// a claims-free spawned spec.
    #[test]
    fn tcb_handoff_anchors() {
        let loader = flat(&read_anchor(LOADER));
        for needle in [
            "tcb_create(spec.tcb_slot,DDENV_MAP_VADDR)",
            "tcb_configure_rdi(",
            "spec.tcb_slot,",
            "ehdr.e_entry,",
            "DDENV_MAP_VADDR,",
        ] {
            assert!(loader.contains(needle), "handoff anchor `{needle}` gone");
        }
        let dd = flat(&read_anchor(DDENV));
        for needle in [
            "pubstructDdenv{",
            "device_count:0",
            "magic:DDENV_MAGIC",
            "pubconstfnnew()",
        ] {
            assert!(dd.contains(needle), "ddenv lost `{needle}`");
        }
        // The proc table's one-live-row-per-band invariant anchors.
        let pt = flat(&read_anchor(PROC_TABLE));
        for needle in [
            "fnmark_exited(",
            "fnmark_killed(",
            "SPAWN_STATE_LIVE",
            "r.band_base==band_base",
        ] {
            assert!(pt.contains(needle), "proc_table lost `{needle}`");
        }
    }

    /// The coverage matrix carries a row per lifecycle stage with the
    /// bound-class columns the lane was commissioned to produce.
    #[test]
    fn coverage_matrix_covers_lifecycle_stages() {
        let report = read_anchor(REPORT_MD);
        let section = report
            .split("## C. Coverage matrix")
            .nth(1)
            .expect("coverage matrix missing")
            .split("## D.")
            .next()
            .expect("coverage matrix not terminated");
        for stage in [
            "preflight",
            "mint",
            "stage",
            "start",
            "record",
            "serve",
            "exit",
            "kill",
            "reap",
            "recycle",
        ] {
            let row = section
                .lines()
                .find(|l| l.contains(stage) && l.starts_with('|'));
            assert!(row.is_some(), "coverage matrix has no `{stage}` row");
        }
        for bound in ["cap authority", "slot geometry", "tid identity", "liveness"] {
            assert!(section.contains(bound), "bound class `{bound}` missing");
        }
    }

    /// This lane's own row stays in `## U-ledger` — successor audit
    /// lanes (`| audit-… |`) append after it at END, so the pin
    /// asserts the row itself verbatim rather than its tail position;
    /// the sidecar exists at the convention path with the required
    /// fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |"))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let init_pos = rows
            .iter()
            .position(|l| l.starts_with("| audit-init-1 |"))
            .expect("the audit-init-1 ledger row is gone");
        let last = rows[init_pos];
        // Rows after audit-init-1 are successor audit lanes appended
        // at END (the audit/ family).
        for next_row in &rows[init_pos + 1..] {
            assert!(
                next_row.starts_with("| audit-") || next_row.starts_with("| a-"),
                "an unexpected U-ledger row follows audit-init-1: {next_row:?}"
            );
        }
        for needle in ["9fd94ac0", "audit/init-1", "findings-filed"] {
            assert!(last.contains(needle), "audit-init-1 row missing `{needle}`");
        }
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH:",
            "SCOPE:",
            "VERDICT:",
            "GATES",
            "findings-filed",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }
}
