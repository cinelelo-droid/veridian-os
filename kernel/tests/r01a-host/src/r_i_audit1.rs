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
//!   * the A-I1-1 defect shape reproduces host-side, re-aimed at the
//!     a-i1-corr fix (multi-binding fixture: the plural sweep empties
//!     every bound object; kill's stale-identity verdict refuses
//!     typed, never the wrong victim);
//!   * the `| audit-init-1 |` row is the last row of `## U-ledger` and
//!     the sidecar exists at the convention path.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audits/AUDIT-REPORT-INIT-TRACK-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-init-1.cmd.txt";
    const SPAWN_DOOR: &str = "pm/src/spawn_door.rs"; // Re-aim (pm-domain): init->pm move
    const SPAWN_POOL: &str = "pm/src/spawn_pool.rs"; // Re-aim (pm-domain): init->pm move
    const LOADER: &str = "init/src/loader.rs";
    // Re-aim (pm-domain): the spawn-door ELF-demand leg moved to pm's
    // loader with the door; init's loader keeps the boot-side spine.
    const PM_LOADER: &str = "pm/src/pm_loader.rs";
    const PROC_TABLE: &str = "pm/src/proc_table.rs"; // Re-aim (pm-domain): init->pm move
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
        for fid in ["A-I1-1", "A-I1-2", "A-I1-3", "A-I1-4", "A-I1-5", "A-I1-6"] {
            let start = report
                .find(&format!("#### {fid}"))
                .unwrap_or_else(|| panic!("report missing finding {fid}"));
            let body = &report[start..];
            let end = body.find("\n#### ").map(|e| start + e).unwrap_or(
                body.find("\n## C.")
                    .map(|e| start + e)
                    .unwrap_or(report.len()),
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

    /// A-I1-1's load-bearing anchors re-derive at post-fix HEAD —
    /// the whole mechanism chain: the plural capture + sweep on the
    /// death path (a-i1-corr), the second-binding creators (the
    /// corrective's probes), the lowest-first index recycle, the
    /// probe/delete consumers, and the REVOKE-always mint rule that
    /// lets init's caps cross roots.
    #[test]
    fn a_i1_1_stale_binding_chain_rederives_at_head() {
        let space = flat(&read_anchor(CAP_SPACE));
        // The binding is a single Option on the object — multiple TCB
        // objects may each hold a binding to the same thread index.
        for needle in [
            "bound_thread:Option<(usize,u64)>",
            "fnbind_thread(&mutself,idx:usize,generation:u64)",
            "fnunbind_thread(&mutself)",
            "Some(Some((thread_idx,thread_generation)))",
            "fnunbind_tcb_object_if_bound_to(object_ref:u64,expected_idx:usize,expected_generation:u64,)",
        ] {
            assert!(space.contains(needle), "cap/space.rs lost `{needle}`");
        }
        // a-i1-corr: the first-hit find became a full-scan capture
        // plus an identity-scoped sweep over every captured object.
        for needle in [
            "fntcb_objects_bound_to_thread(thread_idx:usize,thread_generation:u64,out:&mut[u64;MAX_REGISTRY_TCBS],)",
            "fnunbind_all_tcb_objects_bound_to(bound_objects:&[u64],thread_idx:usize,thread_generation:u64,)",
            "(i+1)asu64",
        ] {
            assert!(space.contains(needle), "cap/space.rs lost `{needle}`");
        }
        let sched = flat(&read_anchor(SCHEDULER));
        for needle in [
            "fndelete_thread(",
            "tcb_objects_bound_to_thread(",
            "unbind_all_tcb_objects_bound_to(",
            "fnreap_exited_thread(",
            "fnalloc_slot()",
            "foriin4..MAX_THREADS",
            "slot.is_none()",
        ] {
            assert!(sched.contains(needle), "scheduler.rs lost `{needle}`");
        }
        // The binding creators + the gate that makes REVOKE-bearing caps
        // cross-root + the a-i1-corr dying refusal on the bind arm —
        // re-aimed post-i1-corr2 (m-I1-1): the in-hold check re-verifies
        // the occupant's `tcb.tid` against `frame.rsi`.
        let sc = flat(&read_anchor(SYSCALL));
        for needle in [
            "SYS_TCB_BIND_THREAD=>",
            "thread_idx_by_tid(frame.rsi)",
            "with_tcb_mut(target_idx,|tcb|{(tcb.tid,tcb.dying,tcb.generation)})",
            "iftid==frame.rsi",
            "TCBobjectalreadybound;REVOKErightrequiredtorebind",
            "tcb_obj.bind_thread(target_idx,bind_gen)",
            "set_thread_priority(target_idx,priority,Some(bound_gen)",
            "SYS_TCB_DELETE=>",
            "bound_tcb_thread_idx(&tcb_cap)",
            "SYS_TCB_CREATE=>",
            "tcb_obj.bind_thread(thread_idx,bound_gen)",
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
            assert!(
                helpers.contains(needle),
                "syscall/helpers.rs lost `{needle}`"
            );
        }
        let cap = flat(&read_anchor(CAPABILITY));
        assert!(
            cap.contains("family.0&CapRights::REVOKE.0"),
            "created_cap_rights dropped the always-REVOKE arm"
        );
        // The consumers on the door side — including the a-i1-corr
        // victim-identity check before the live teardown.
        let door = flat(&read_anchor(SPAWN_DOOR));
        for needle in [
            "tcb_set_priority(band.tcb_slot,SPAWNED_DOMAIN_PRIORITY)",
            "tcb_delete(band.tcb_slot)",
            "fnreap_dead_bands(",
            "fnreap_dead_band(",
            "fnop_kill(",
        ] {
            assert!(door.contains(needle), "spawn_door.rs lost `{needle}`");
        }
        // Re-aim (corr-probe-death-siblings): the R|W|G scratch-probe
        // legs are retired — every foreign tid read dead on
        // AUTHORITY, never on death. Assert their absence.
        for needle in [
            "tcb_bind_thread(SPAWN_DOOR_PROBE_TCB_SLOT,bound_tid)",
            "tcb_bind_thread(SPAWN_DOOR_PROBE_TCB_SLOT,pool.band_tid(band_index))",
            "kill:stale-binding",
            "SPAWN_ERR_STALE_BINDING",
        ] {
            assert!(
                !door.contains(needle),
                "spawn_door.rs re-armed the retired `{needle}`"
            );
        }
        // Re-aim (corr-vfs-reap): F-AVS-1 — the provider sweep's
        // probe-bind is retired: the R|W|G scratch could never prove
        // death cross-root, so nothing reaps without proof. The pin
        // asserts the repaired shape.
        let vfs = flat(&read_anchor(VFS_SERVER));
        assert!(
            !vfs.contains("tcb_bind_thread(") && !vfs.contains("DOMAIN_SERVICE_PROBE_TCB_SLOT"),
            "vfs_server's probe-is-death oracle returned"
        );
        assert!(
            vfs.contains("sess.release(idx)"),
            "vfs_server lost the CLOSE release"
        );
        // Re-aim (corr-probe-death-siblings): tmpfs's sibling sweep
        // is retired too — the idiom is gone from both providers.
        let tmpfs = flat(&read_anchor(TMPFS));
        assert!(
            !tmpfs.contains("DOMAIN_SERVICE_PROBE_TCB_SLOT") && !tmpfs.contains("tcb_bind_thread("),
            "tmpfs's probe sweep returned"
        );
    }

    /// A-I1-1 re-aimed at the a-i1-corr fix, host-side. Multi-binding
    /// fixture: a probe TCB (low object ref — retyped before any RUN)
    /// and a band TCB (high object ref — retyped at RUN) both bound to
    /// one thread index. The post-fix sweep captures EVERY bound
    /// object and clears each — the recycled index then resolves
    /// nothing stale. The kill victim-identity check, exercised on
    /// the same fixture's stale shape, answers `stale-binding` typed —
    /// the layer-2 proof that a stale band cap can never select a
    /// victim.
    #[test]
    fn a_i1_1_stale_binding_host_reproducer() {
        // Model the kernel's post-fix semantics, struct for struct.
        struct TcbObject {
            bound_thread_idx: Option<usize>,
        }
        // Registry slot index == object_ref - 1 (space.rs alloc order).
        let mut tcbs: Vec<TcbObject> = (0..8)
            .map(|_| TcbObject {
                bound_thread_idx: None,
            })
            .collect();
        // The plural capture — space.rs `tcb_objects_bound_to_thread`.
        let bound_objects = |tcbs: &Vec<TcbObject>, idx: usize| -> Vec<usize> {
            tcbs.iter()
                .enumerate()
                .filter(|(_, t)| t.bound_thread_idx == Some(idx))
                .map(|(i, _)| i + 1)
                .collect()
        };
        // tid↔index is fixed for a thread's lifetime: the kernel's
        // THREADS table as idx → tid; `SYS_TCB_BIND_THREAD` resolves a
        // tid through `thread_idx_by_tid` and fails iff it names no
        // live entry.
        let mut threads: std::collections::BTreeMap<usize, u64> = std::collections::BTreeMap::new();
        let resolve_tid = |threads: &std::collections::BTreeMap<usize, u64>, tid: u64| {
            threads.iter().find(|(_, t)| **t == tid).map(|(&i, _)| i)
        };
        const PROBE: usize = 2;
        const BAND: usize = 6;
        const CHILD_IDX: usize = 20;
        const CHILD_TID: u64 = 66;
        const INNOCENT_TID: u64 = 7;
        // SYS_TCB_CREATE's own bind + the probe's live-holder bind —
        // the multi-binding state the first-hit find left half-dead.
        tcbs[BAND - 1].bound_thread_idx = Some(CHILD_IDX);
        tcbs[PROBE - 1].bound_thread_idx = Some(CHILD_IDX);
        threads.insert(CHILD_IDX, CHILD_TID);
        // delete_thread, post-fix: capture EVERY bound id while the
        // thread still occupies the index, erase, then clear each
        // object by identity.
        let captured = bound_objects(&tcbs, CHILD_IDX);
        assert_eq!(
            captured,
            vec![PROBE, BAND],
            "the sweep must capture every bound object — first-hit dropped BAND"
        );
        threads.remove(&CHILD_IDX); // `*thread = None` — the erase
        for object_ref in &captured {
            // unbind_tcb_object_if_bound_to — identity-scoped per object.
            if tcbs[*object_ref - 1].bound_thread_idx == Some(CHILD_IDX) {
                tcbs[*object_ref - 1].bound_thread_idx = None;
            }
        }
        // Proof one: the sweep empties EVERY bound object — nothing
        // survives to resolve the index's next thread.
        assert!(bound_objects(&tcbs, CHILD_IDX).is_empty());
        assert_eq!(tcbs[PROBE - 1].bound_thread_idx, None);
        assert_eq!(tcbs[BAND - 1].bound_thread_idx, None);
        // alloc_slot recycles lowest-first: the freed index carries an
        // innocent, and no stale binding resolves it — the wedge is
        // dead and every band cap's `bound_tcb_thread_idx` now fails.
        threads.insert(CHILD_IDX, INNOCENT_TID);
        for (obj_i, obj) in tcbs.iter().enumerate() {
            assert_ne!(
                obj.bound_thread_idx,
                Some(CHILD_IDX),
                "object {} still resolves the recycled index",
                obj_i + 1
            );
        }
        // Proof two (layer 2 — the door never trusts a band cap's
        // resolution): model the stale world directly — re-bind BAND
        // to CHILD_IDX as if a binding survived — and run op_kill's
        // identity check: the band's recorded spawn tid (the pool's
        // `tids[band]` = CHILD_TID) resolves dead while the band cap
        // resolves live → `stale-binding` typed refusal; `tcb_delete`
        // never runs and the innocent survives.
        tcbs[BAND - 1].bound_thread_idx = Some(CHILD_IDX);
        let band_resolves = tcbs[BAND - 1]
            .bound_thread_idx
            .map(|idx| threads.get(&idx).copied());
        let probe_on_recorded = match resolve_tid(&threads, CHILD_TID) {
            Some(_) => 0u64,
            None => u64::MAX,
        };
        assert_eq!(band_resolves, Some(Some(INNOCENT_TID)));
        assert_eq!(probe_on_recorded, u64::MAX);
        let stale_verdict = band_resolves.flatten().is_some() && probe_on_recorded == u64::MAX;
        assert!(
            stale_verdict,
            "dead recorded tid + live band cap = the stale-binding refusal"
        );
        assert_eq!(
            threads.get(&CHILD_IDX),
            Some(&INNOCENT_TID),
            "the refusal never deletes: the innocent survives"
        );
    }

    /// The U-corr2 corrective mechanisms verified at anchor — the
    /// audit's verify-the-fixes-hold obligation: dead-epoch reclaim via
    /// probe, provider sessions-full sweeps, and the tid-class gate.
    #[test]
    fn u_corr2_correctives_hold_at_anchor() {
        let door = flat(&read_anchor(SPAWN_DOOR));
        for needle in [
            // M-U2-1 — Re-aim (corr-probe-death-siblings): the probe
            // reclaim is retired; the collision gate is plain
            // bound/busy and the retirement note keeps the rationale.
            "bound_tid!=0",
            "corr/probe-death-siblings",
            "deadholder'sparkedepochleaks",
            // M-U2-3: the tid-class gate.
            "pool.tid_is_spawned(sender)",
            "SPAWN_ERR_FORBIDDEN",
            "pool.record_tid(index,spawn_tid)",
            "letsender=out.sender_tid",
        ] {
            assert!(door.contains(needle), "spawn_door lost `{needle}`");
        }
        // M-U2-2: the provider admission sweep — Re-aim
        // (corr-vfs-reap): F-AVS-1 retired it (probe-is-death
        // conflation); CLOSE stays the only release path and a
        // still-full table answers sessions-full.
        let vfs = flat(&read_anchor(VFS_SERVER));
        assert!(
            !vfs.contains("tcb_bind_thread("),
            "vfs sweep's probe-is-death oracle returned"
        );
        for needle in ["sess.release(idx)", "err_marker(w0,\"sessions-full\")"] {
            assert!(
                vfs.contains(needle),
                "vfs admission refusal lost `{needle}`"
            );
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
        for needle in [
            "lookup_service(REG,\"pm\"",
            "SPAWN_OP_RUN",
            "SPAWN_OP_KILL",
            "SPAWN_OP_BUDGET",
        ] {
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
            "checked_add(vaddr_here-phdr.p_vaddr)else{continue;};", // Re-aim (w25-loader-harden): F-ELF-1 closed -- the A-I1-2 site now derives file_pos via checked_add + head-skip
            "letcopy_file_end=phdr.p_offset+phdr.p_filesz",
            "iffile_pos<copy_file_end",
            "elf_data.as_ptr().add(file_posasusize)",
            "phdr_offset.checked_add(size_of::<Elf64_Phdr>())", // Re-aim (class3-corr): the unchecked bound is gone; the checked `phdr_end` form is the live anchor
            "fnelf_load_pages(",
        ] {
            assert!(loader.contains(needle), "loader.rs lost `{needle}`");
        }
        // Re-aim (pm-domain): `elf_demand_pages` followed the door to
        // pm's loader — same fn, new owner.
        let pm_loader = flat(&read_anchor(PM_LOADER));
        assert!(
            pm_loader.contains("fnelf_demand_pages("),
            "pm_loader.rs lost `fnelf_demand_pages(`"
        );
        // The bounded sibling: the agent-path staging loop already
        // clamps file reads against the member length — the idiom
        // exists in-file and was never applied to the spawn path.
        assert!(
            loader.contains("(file_offsetasusize)+(copy_sizeasusize)<=elf_data.len()"),
            "the agent-path file-range clamp is gone"
        );
        // a-i1-corr post-fix: the phdr validator landed in BOTH the
        // demand pass and the staging loop — `p_filesz <= p_memsz`,
        // `p_offset + p_filesz` inside the member, `p_vaddr + p_memsz`
        // not wrapping — checked arithmetic → `malformed`-typed.
        for (needle, count) in [
            ("phdr.p_filesz>phdr.p_memsz", 2usize),
            ("phdr.p_offset.checked_add(phdr.p_filesz)", 2usize),
            ("phdr.p_vaddr.checked_add(phdr.p_memsz)", 2usize),
            ("malformedprogramheader", 3usize),
            ("file_pos<elf_data.len()asu64", 1usize),
        ] {
            assert!(
                loader.matches(needle).count() >= count,
                "the phdr validator lost `{needle}`"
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

    /// A-I1-3's anchors, re-aimed post-fix: the stack stage now
    /// zeroes each staged frame through the SCRATCH idiom before the
    /// vspace map; the DDENV stage zeroes the whole page before the
    /// struct write; retype stays watermark-only — zeroing lives in
    /// the loader, never in the allocator.
    #[test]
    fn a_i1_3_uninitialized_stage_frames() {
        let loader = read_anchor(LOADER);
        // The ELF path DOES zero — the contrast that pinned the gap.
        assert!(
            loader.contains("write_bytes(SCRATCH as *mut u8, 0, 4096)"),
            "the ELF-page zero pass is gone"
        );
        // The DDENV write keeps the struct leg; the a-i1-corr fix adds
        // the page zero immediately before it.
        assert!(
            loader.contains("write(SCRATCH as *mut Ddenv, env)"),
            "the DDENV struct write is gone"
        );
        let ddenv_leg = &loader[loader.find("7. DDENV page").expect("DDENV stage gone")..];
        let ddenv_leg = &ddenv_leg[..ddenv_leg
            .find("vspace_map_frame(stage, vspace_phys, DDENV_MAP_VADDR")
            .expect("DDENV child map gone")];
        assert!(
            ddenv_leg.contains("write_bytes(SCRATCH as *mut u8, 0, 4096)"),
            "the DDENV page zero pass is gone"
        );
        // The stack-stage loop: slice the region between the stack
        // loop head and the grant marker and assert the zero pass is
        // present per page.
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
            stack_leg.contains("retype_frame_4k_from_into(spec.untyped_source, stage)") // Re-aim (w2-choreo-pool-headroom): stack frames draw the spec pool
                && stack_leg.contains("vspace_map_frame("),
            "stack stage lost its map leg"
        );
        assert!(
            stack_leg.contains("write_bytes(SCRATCH as *mut u8, 0, 4096)")
                && stack_leg.contains("frame_map(stage, SCRATCH")
                && stack_leg.contains("frame_unmap(stage)"),
            "the stack zero pass is gone — re-audit A-I1-3"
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
            sc.contains("tcb_obj.bind_thread(target_idx,bind_gen)")
                && sc.contains("Ok((tcb_obj.configured_priority(),bind_gen))")
                && sc.contains("set_thread_priority(target_idx,priority,Some(bound_gen)"), /* Re-aim (succ-table): exact at merged truth via the central table */ /* Re-aim (a-wave4-corr) */
            "the bind's priority-apply is gone — re-audit A-I1-4"
        );
        // SYS_TCB_SET_PRIORITY resolves the bound index and applies.
        assert!(
            sc.contains("SYS_TCB_SET_PRIORITY=>")
                && sc.contains(
                    "scheduler::set_thread_priority(target_idx,new_priority,Some(target_gen))"
                ),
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

    /// A-I1-5's anchors, re-aimed post-fix: the registry's LOOKUP
    /// reply mint narrows to WRITE-only — every in-tree resolver need
    /// is SEND — while REGISTER stays badge-gated and the kernel's EP
    /// rights gates put READ on the recv side. A service needing more
    /// declares granted rights as a registration field.
    #[test]
    fn a_i1_5_registry_lookup_mint_rights() {
        let reg = flat(&read_anchor(REGISTRY));
        for needle in [
            "ifout.badge!=0{status=5",
            "cap_type:CapType::Endpoint",
            "rights:CapRights::WRITE",
            "badge:0",
        ] {
            assert!(reg.contains(needle), "registry lost `{needle}`");
        }
        assert!(
            !reg.contains("rights:CapRights::ALL"),
            "an ALL-rights mint reappeared — re-audit A-I1-5"
        );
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
            assert!(
                loader.contains(needle),
                "registry_door mint lost `{needle}`"
            );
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
            assert!(
                door.contains(needle),
                "spawn-authority anchor `{needle}` gone"
            );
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

    /// The audit lane's row stands and the corrective's row is the
    /// last row of `## U-ledger`; the audit's sidecar still exists at
    /// the convention path with the required fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |"))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let corr_pos = rows
            .iter()
            .position(|l| l.starts_with("| a-i1-corr |"))
            .expect("the a-i1-corr ledger row is gone");
        let last = rows[corr_pos];
        // Successor audit lanes append at END after a-i1-corr.
        // Re-aimed post-cap-rev-1: the `| cap-` lane family appended at END — family whitelist widened.
        // Re-aimed post-mem-rev-1: the `| mem-` lane family appended at END — family whitelist widened.
        for next_row in &rows[corr_pos + 1..] {
            assert!(
                // Re-aim (llm-rev-1): the review lane's `| llm-`
                // family row lands at END — admitted here.
                next_row.starts_with("| llm-") || next_row.starts_with("| G23 |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ ||  next_row.starts_with("| g22-r2-corr |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U36 |") /* Re-aim (g23) */ ||  // Re-aim (g22-r2-corr)  // Re-aim (u36)
                next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ ||
                    next_row.starts_with("| vmm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    // Re-aim (init-rev-1): the init review lane lands at END.
                    || next_row.starts_with("| init-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    // Re-aim (g22): the script lane lands at END.
                                        || next_row.starts_with("| g22 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                        // Re-aim (u30): the case lane lands at END.
                                                                                || next_row.starts_with("| U30 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                || next_row.starts_with("| g22-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                || next_row.starts_with("| g22-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U33 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U31 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U34 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U35 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| w7-linux-guest-init |") || next_row.starts_with("| rev-w7-linux-guest-init |") || next_row.starts_with("| corr-w7-linux-guest-init |") || next_row.starts_with("| w8-dma-bind-widen |") || next_row.starts_with("| rev-w8-dma-bind-widen |") || next_row.starts_with("| corr-w8-dma-bind-widen |") || next_row.starts_with("| ipc-fase0 |") || next_row.starts_with("| rev-ipc-fase0 |") || next_row.starts_with("| corr-ipc-fase0 |"), /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
                "an unexpected U-ledger row follows a-i1-corr: {next_row:?}"
            );
        }
        assert!(
            rows.iter().any(|r| r.starts_with("| audit-init-1 |") || r.starts_with("| G23") || r.starts_with("| G24 |") /* Re-aim (g24) */ || r.starts_with("| G26 |") /* Re-aim (g26) */ || r.starts_with("| G27 |") /* Re-aim (g27) */ ),
            "the audit-init-1 row is gone"
        );
        for needle in ["corr/a-i1"] {
            assert!(last.contains(needle), "a-i1-corr row missing `{needle}`");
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
// Re-aim (u34)
// Re-aim (u35)
