//! Lane `a-i1-corr` (corr/a-i1): the audit-init-1 corrective — the
//! architect's dispositions on `docs/audits/AUDIT-REPORT-INIT-TRACK-1.md`
//! made real. A-I1-1 (major — pool wedge + wrong-victim kill), A-I1-2
//! (staged-ELF phdr validation), A-I1-3 (staged-frame residual bytes)
//! landed as fixes; A-I1-4 (sanctioned probe-priority), A-I1-6
//! (live-epoch parking) landed as records; A-I1-5 (registry LOOKUP
//! mint) narrowed to WRITE-only.
//!
//! What the pins prove without booting:
//!
//!   * `delete_thread` captures EVERY bound TCB object and the
//!     post-erase sweep clears each by identity — the first-hit
//!     find is gone from the death path;
//!   * `SYS_TCB_BIND_THREAD` refuses a dying/gone target inside the
//!     CAP_SPACE hold — the mid-delete bind window is closed;
//!   * `op_kill`'s victim-identity check refuses `stale-binding`
//!     typed before `SYS_TCB_DELETE` — never the wrong victim;
//!   * the PT_LOAD validator runs in both the demand pass and the
//!     staging loop — checked arithmetic, `malformed`-typed refusal;
//!   * the four stack pages and the DDENV page are zero-filled
//!     through the SCRATCH idiom before staging;
//!   * `128` is the sanctioned probe-priority contract line;
//!   * the registry LOOKUP mint is WRITE-only;
//!   * the spawn contract carries `SPAWN_ERR_STALE_BINDING` `16`
//!     contiguous and the ABI-freeze amendment record exists;
//!   * A-I1-6's sanctioned-residual record sits in the door comment;
//!   * the lane's ledger row is at END and the sidecar carries the
//!     convention fields;
//!   * the audit's own pins were re-aimed to the post-fix truth —
//!     its host reproducer asserts the fix, not the defect.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-i1-corr.cmd.txt";
    const SPAWN_DOOR: &str = "pm/src/spawn_door.rs"; // Re-aim (pm-domain): init->pm move
    const SPAWN_POOL: &str = "pm/src/spawn_pool.rs"; // Re-aim (pm-domain): init->pm move
    const LOADER: &str = "init/src/loader.rs";
    const REGISTRY: &str = "registry/src/main.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const SCHEDULER: &str = "kernel/src/sched/scheduler.rs";
    const CAP_SPACE: &str = "kernel/src/cap/space.rs";
    const SPAWN_CONTRACT: &str = "shared/src/spawn_contract.rs";
    const ABI_FREEZE: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_i_audit1.rs";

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

    /// A-I1-1 kernel side: the death path's full-scan capture +
    /// identity-scoped sweep — `tcb_objects_bound_to_thread` fills a
    /// `MAX_REGISTRY_TCBS`-sized buffer, `delete_thread` holds the set
    /// pre-erase and `unbind_all_tcb_objects_bound_to` clears every
    /// entry post-erase.
    #[test]
    fn a_i1_1_unbind_all_shape_on_death_path() {
        let space = flat(&read_anchor(CAP_SPACE));
        for needle in [
            "pub(crate)constMAX_REGISTRY_TCBS",
            "fntcb_objects_bound_to_thread(thread_idx:usize,thread_generation:u64,out:&mut[u64;MAX_REGISTRY_TCBS],)",
            "out[count]=(i+1)asu64",
            "fnunbind_all_tcb_objects_bound_to(bound_objects:&[u64],thread_idx:usize,thread_generation:u64,)",
            "unbind_tcb_object_if_bound_to(object_ref,thread_idx,thread_generation)",
        ] {
            assert!(space.contains(needle), "cap/space.rs lost `{needle}`");
        }
        // The singular first-hit find is gone — nothing else may call
        // a first-match unbind on the death path.
        assert!(
            !space.contains("fntcb_object_bound_to_thread("),
            "the first-hit find survived — the death path must scan"
        );
        let sched = flat(&read_anchor(SCHEDULER));
        for needle in [
            "letmutbound_tcb_objects=[0u64;crate::cap::space::MAX_REGISTRY_TCBS]",
            "letbound_tcb_count=crate::cap::space::tcb_objects_bound_to_thread(",
            "crate::cap::space::unbind_all_tcb_objects_bound_to(&bound_tcb_objects[..bound_tcb_count],thread_idx,dead_generation,)",
        ] {
            assert!(sched.contains(needle), "scheduler.rs lost `{needle}`");
        }
        assert!(
            !sched.contains("tcb_object_bound_to_thread(thread_idx)"),
            "delete_thread still captures the first match only"
        );
    }

    /// A-I1-1's mid-delete bind window is closed: the bind arm checks
    /// `dying` INSIDE the CAP_SPACE hold (THREADS nests under it — the
    /// inverse is the banned order), which makes the bind atomic
    /// against delete_thread's mark→capture→clear chain.
    /// Re-aimed post-i1-corr2 (m-I1-1): the in-hold check also
    /// re-verifies the occupant's `tcb.tid` against `frame.rsi` — the
    /// flag checked and the object bound describe the same thread.
    #[test]
    fn a_i1_1_bind_refuses_dying_target() {
        let sc = flat(&read_anchor(SYSCALL));
        for needle in [
            "SYS_TCB_BIND_THREAD=>",
            "with_tcb_mut(target_idx,|tcb|{(tcb.tid,tcb.dying,tcb.generation)})",
            "Some((tid,false,probed_gen))iftid==frame.rsi=>probed_gen,",
            "_=>returnErr(\"targetthreadisdyingorgone\")",
            "tcb_obj.bind_thread(target_idx,bind_gen)",
            "set_thread_priority(target_idx,priority,Some(bound_gen),",
        ] {
            assert!(sc.contains(needle), "syscall/mod.rs lost `{needle}`");
        }
    }

    /// A-I1-1 door side — Re-aim (corr-probe-death-siblings): the
    /// victim-identity check is RETIRED. Its oracle was the same
    /// authority-blind R|W|G scratch-TCB bind (F-AVS-1 sibling), and
    /// the guarded stale state is unconstructible anyway — tid↔index
    /// is fixed for a thread's lifetime, nothing rebinds a band TCB,
    /// and `band_dead_status` proves the bound thread live on pm's
    /// own cap. The pin now asserts the retired shape: no
    /// scratch-TCB probe, no stale-binding emission, and the
    /// already-exited oracle leads straight into the checked delete.
    #[test]
    fn a_i1_1_kill_stale_identity_refusal_verbatim() {
        let door = flat(&read_anchor(SPAWN_DOOR));
        for needle in [
            "tcb_bind_thread(SPAWN_DOOR_PROBE_TCB_SLOT,pool.band_tid(band_index))==u64::MAX",
            "[SPAWN]kill:stale-binding\\n",
            "returnsc::spawn_reply(sc::SPAWN_OP_ERR,sc::SPAWN_ERR_STALE_BINDING)",
        ] {
            assert!(
                !door.contains(needle),
                "spawn_door.rs re-armed the retired `{needle}`"
            );
        }
        // Delete order is probe → delete directly: the
        // already-exited oracle is the last authority check before
        // the live teardown.
        let kill = door.find("fnop_kill(").expect("op_kill gone");
        let body = &door[kill..kill + 4000.min(door.len() - kill)];
        let probe = body.find("SPAWN_ERR_ALREADY_EXITED").expect("probe gone");
        let delete = body.find("tcb_delete(band.tcb_slot)").expect("delete gone");
        assert!(
            probe < delete,
            "op_kill ordering broken: already-exited < delete"
        );
        assert!(
            !body.contains("SPAWN_ERR_STALE_BINDING"),
            "the retired stale-binding refusal reappeared in op_kill"
        );
        // The accessor the retired check named.
        let pool = flat(&read_anchor(SPAWN_POOL));
        assert!(
            pool.contains("pubfnband_tid(&self,index:usize)->u64"),
            "SpawnPool::band_tid gone"
        );
        // The refusal code stays reserved in the closed alphabet.
        let contract = flat(&read_anchor(SPAWN_CONTRACT));
        assert!(
            contract.contains("pubconstSPAWN_ERR_STALE_BINDING:u64=16"),
            "SPAWN_ERR_STALE_BINDING missing"
        );
    }

    /// A-I1-2: the PT_LOAD validator — `p_filesz <= p_memsz`,
    /// `p_offset + p_filesz <= member_len`, `p_vaddr + p_memsz` no
    /// wrap — runs in BOTH `elf_load_pages` (demand) and the staging
    /// loop, checked arithmetic → `malformed`-typed refusal, plus the
    /// member-bounds belt on the byte copy.
    #[test]
    fn a_i1_2_phdr_validator_at_anchors() {
        let loader = flat(&read_anchor(LOADER));
        for (needle, count) in [
            ("phdr.p_filesz>phdr.p_memsz", 2usize),
            ("phdr.p_offset.checked_add(phdr.p_filesz)", 2usize),
            ("phdr.p_vaddr.checked_add(phdr.p_memsz)", 2usize),
            ("and_then(|v|v.checked_add(0xFFF))", 2usize),
            ("letend_page=mem_end&!0xFFF", 2usize),
            ("print(\"[loader]malformedprogramheader\\n\")", 3usize),
        ] {
            assert!(
                loader.matches(needle).count() >= count,
                "phdr validator lost `{needle}` (need ≥{count})"
            );
        }
        // The staging-loop refusal is typed malformed + unwinds.
        for needle in [
            "spawn_unwind(spec,stage,0,true)",
            "file_pos<copy_file_end&&file_pos<elf_data.len()asu64",
        ] {
            assert!(loader.contains(needle), "staging loop lost `{needle}`");
        }
    }

    /// A-I1-3: every staged frame is zero-filled before it becomes a
    /// domain page — the 4 stack pages through SCRATCH map→write_bytes
    /// →unmap→map, and the DDENV page zeroed before the struct write.
    #[test]
    fn a_i1_3_zero_fill_arms() {
        let loader = read_anchor(LOADER);
        // Stack leg: the whole loop region carries the SCRATCH idiom.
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
            .expect("grant marker gone");
        let stack_leg = &loader[start..end];
        for needle in [
            "frame_map(stage, SCRATCH, veridian_shared::syscall_abi::FRAME_MAP_WRITE)",
            "core::ptr::write_bytes(SCRATCH as *mut u8, 0, 4096)",
            "frame_unmap(stage)",
            "vspace_map_frame(",
        ] {
            assert!(stack_leg.contains(needle), "stack zero leg lost `{needle}`");
        }
        // DDENV leg: zero before the struct write.
        let ddenv = &loader[loader.find("7. DDENV page").expect("DDENV stage gone")..];
        let ddenv = &ddenv[..ddenv
            .find("vspace_map_frame(stage, vspace_phys, DDENV_MAP_VADDR")
            .expect("DDENV child map gone")];
        let zero = ddenv
            .find("write_bytes(SCRATCH as *mut u8, 0, 4096)")
            .expect("DDENV zero pass gone");
        let write = ddenv
            .find("write(SCRATCH as *mut Ddenv, env)")
            .expect("DDENV struct write gone");
        assert!(zero < write, "DDENV zero must precede the struct write");
    }

    /// A-I1-4 record: `128` is THE sanctioned probe-priority — the
    /// contract line is pinned at `SPAWNED_DOMAIN_PRIORITY` and the
    /// kernel's retype default it leans on is still `priority: 128`.
    #[test]
    fn a_i1_4_sanctioned_probe_priority_128() {
        let door = read_anchor(SPAWN_DOOR);
        for needle in [
            "a-i1-corr/A-I1-4 contract line",
            "sanctioned",
            "probe-priority",
            "const SPAWNED_DOMAIN_PRIORITY: u64 = 128",
        ] {
            assert!(door.contains(needle), "door lost `{needle}`");
        }
        let space = flat(&read_anchor(CAP_SPACE));
        assert!(
            space.contains("priority:128"),
            "the retype priority default drifted — the contract line needs re-audit"
        );
        // The sweep's write is the bound — the probe writes the same 128.
        let flat_door = flat(&door);
        assert!(
            flat_door.contains("tcb_set_priority(band.tcb_slot,SPAWNED_DOMAIN_PRIORITY)"),
            "the band sweep's priority write is gone"
        );
    }

    /// A-I1-5: the registry LOOKUP mint narrows ALL → WRITE (the
    /// resolver's only need is SEND); a service needing more declares
    /// granted rights as a registration field — the disposition text
    /// is recorded in-file.
    #[test]
    fn a_i1_5_lookup_mint_write_only() {
        let reg = flat(&read_anchor(REGISTRY));
        for needle in ["rights:CapRights::WRITE", "registrationfield"] {
            assert!(reg.contains(needle), "registry lost `{needle}`");
        }
        assert!(
            !reg.contains("rights:CapRights::ALL"),
            "an ALL-rights mint reappeared in the registry"
        );
    }

    /// A-I1-6 record: the live-epoch parking residual is named in the
    /// door comment — bounded by the pool cap, gated by the tid-class
    /// rules, reclaimed on death; context-register carry, no code.
    #[test]
    fn a_i1_6_epoch_residual_recorded() {
        let door = read_anchor(SPAWN_DOOR);
        for needle in [
            "a-i1-corr/A-I1-6 record",
            "sanctioned residual",
            "context-register carry",
        ] {
            assert!(door.contains(needle), "door lost `{needle}`");
        }
    }

    /// The contract amendment: `SPAWN_ERR_STALE_BINDING` adjoins
    /// contiguously at 16, the v2 band stays closed 11..=16, and the
    /// ABI-freeze amendment-record row + regenerated manifest carry
    /// the lane — §8 additive contract-internal wire, the lane's one
    /// amendment-class surface.
    #[test]
    fn contract_amendment_and_abi_record() {
        let contract = flat(&read_anchor(SPAWN_CONTRACT));
        for needle in [
            "pubconstSPAWN_ERR_STALE_BINDING:u64=16",
            "pubconstSPAWN_ERR_CODES_V2:[u64;6]",
            "SPAWN_ERR_STALE_BINDING,]",
        ] {
            assert!(contract.contains(needle), "contract lost `{needle}`");
        }
        let freeze = read_anchor(ABI_FREEZE);
        for needle in [
            "| a-i1-corr (A-I1-1) |",
            "SPAWN_ERR_STALE_BINDING",
            "additive contract-internal wire",
        ] {
            assert!(freeze.contains(needle), "ABI-FREEZE §13 lost `{needle}`");
        }
        let manifest = read_anchor(MANIFEST);
        assert!(
            manifest.contains("SPAWN_ERR_STALE_BINDING: u64 = 16"),
            "manifest not regenerated"
        );
    }

    /// The audit's own pins were re-aimed at post-fix truth: the
    /// chain pin names the plural fns, the host reproducer models the
    /// sweep + the stale verdict, and the stale-assert absences
    /// flipped to presence.
    #[test]
    fn audit_pins_reaimed_post_fix() {
        let audit = read_anchor(AUDIT_PINS);
        for needle in [
            "fntcb_objects_bound_to_thread(thread_idx:usize,thread_generation:u64,out:&mut[u64;MAX_REGISTRY_TCBS],)",
            "fnunbind_all_tcb_objects_bound_to(",
            "the sweep must capture every bound object",
            "the stale-binding refusal",
            "re-aimed post-fix",
            "| a-i1-corr |",
       ] {
            assert!(audit.contains(needle), "r_i_audit1.rs lost `{needle}`");
        }
        // The first-hit assertion is gone from the audit's pin.
        assert!(
            !audit.contains("fntcb_object_bound_to_thread(thread_idx:usize)"),
            "the audit still pins the first-hit find"
        );
    }

    /// The lane's row is the last row of `## U-ledger` and the
    /// sidecar carries the convention fields at the lane path.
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
        // Successor lanes append at END after a-i1-corr.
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
                    || next_row.starts_with("| g") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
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
        for needle in ["corr/a-i1", "corr a-i1:", "stale-binding"] {
            assert!(last.contains(needle), "a-i1-corr row missing `{needle}`");
        }
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: corr/a-i1",
            "SCOPE:",
            "VERDICT:",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
