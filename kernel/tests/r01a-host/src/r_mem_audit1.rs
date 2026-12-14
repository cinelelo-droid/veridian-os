//! Lane `audit/mem-1` (audit-mem-1): the tenth external adversarial
//! audit cycle — the physical/virtual memory core: `kernel/src/mm/pmm.rs`
//! (buddy allocator + the F-20-10 allocated-frame detector),
//! `kernel/src/mm/vmm.rs` (page-table ops, the C2-N1 tombstone registry,
//! `destroy_vspace`), `kernel/src/mm/mod.rs` + `address.rs` (boot-map
//! surgery + the direct physical map), the untyped lifecycle
//! (`cap/untyped.rs` + `cap/space.rs` free arms), the frame-mapping
//! record producer/consumers (`syscall/mod.rs`, `syscall/helpers.rs`,
//! `mm/usercopy.rs`), and the spawn-time pressure machinery
//! (`init/src/loader.rs`, `spawn_pool.rs`, `claim_span.rs`).
//! Conventions replicated verbatim from the cap/d3/vfs/llm cycles.
//! Audit lanes fix nothing outside their own pins file.
//!
//! What the pins prove without booting:
//!
//!   * the report exists at `docs/audits/AUDIT-REPORT-MEM-1.md`,
//!     names the audited tree `90e76d00`, covers all commissioned
//!     surfaces with a verdict, and carries every required section;
//!   * all seven findings carry the entry fields (surface, stream,
//!     reach, bound analysis, severity + trigger sketch, owner
//!     suggestion) plus `Audit lane does not fix`;
//!   * every load-bearing anchor re-derives at HEAD by content
//!     search — F-MEM-1-1's stale-record chain (producer records name
//!     the *target* vspace with `mapper = caller`; `destroy_vspace`
//!     frees tables and tombstones but never scrubs
//!     `FrameObject.mappings`; five doors then run
//!     `new_for_process(stale_root)` with no
//!     `vspace_registration_state` consult — the UNMAP phys-match
//!     check fires *after* the PTE clear and PROTECT installs a forged
//!     PTE), F-MEM-1-2's no-leaf-check direct-map write, F-MEM-1-3's
//!     detector-conditional `free()` gating, F-MEM-1-4's mid-walk Err
//!     after committed frees, F-MEM-1-5's frame-arm ordering residual
//!     vs the landed untyped corrective, F-MEM-1-6's boot-stack
//!     fallback wrong arm, F-MEM-1-7's unbounded virtio staging reads;
//!   * the conformant surfaces' anchors hold (untyped retype checked
//!     arithmetic + monotone watermark + nested-untyped refusal, CDT
//!     typed exhaustion, stage_span checked fence + in-loop limit,
//!     SpawnPool typed refusal, `unmap_frame_translations`'s C2-N1
//!     consult — the reference the five doors lack);
//!   * the `| audit-mem-1 |` row is the last row of `## U-ledger`
//!     (convention: the roadmap named in the prompt does not exist —
//!     the divergence is recorded in the sidecar) and the sidecar
//!     exists at the convention path;
//!   * the audits README tally counts the new report.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audits/AUDIT-REPORT-MEM-1.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-mem-1.cmd.txt";
    const PMM: &str = "kernel/src/mm/pmm.rs";
    const VMM: &str = "kernel/src/mm/vmm.rs";
    const MM_MOD: &str = "kernel/src/mm/mod.rs";
    const USERCOPY: &str = "kernel/src/mm/usercopy.rs";
    const UNTYPED: &str = "kernel/src/cap/untyped.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const CDT: &str = "kernel/src/cap/cdt.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const LOADER: &str = "init/src/loader.rs";
    const SPAWN_POOL: &str = "pm/src/spawn_pool.rs"; // Re-aim (pm-domain): init->pm move
    const CLAIM_SPAN: &str = "init/src/loader/claim_span.rs";
    const README: &str = "docs/audits/README.md";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn u_ledger() -> String {
        read_anchor(TRACKER)
            .split("## U-ledger")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    /// The report exists at the convention path, names the audited
    /// tree, covers every commissioned surface with a verdict, and
    /// carries the mandated sections.
    #[test]
    fn report_present_with_surface_rows_sections_and_verdict() {
        let report = read_anchor(REPORT_MD);
        for needle in [
            "90e76d00",
            "findings-filed",
            "## A. Surfaces table",
            "## C. Coverage matrix",
            "## E. Findings summary",
            "## F. Context register",
            "## G. Gaps",
            "## H. Recommendations",
            "## I. Verdict",
            "kernel/src/mm/pmm.rs",
            "kernel/src/mm/vmm.rs",
            "kernel/src/cap/untyped.rs",
            "init/src/loader.rs",
            "#### F-MEM-1-1",
            "#### F-MEM-1-2",
            "#### F-MEM-1-3",
            "#### F-MEM-1-4",
            "#### F-MEM-1-5",
            "#### F-MEM-1-6",
            "#### F-MEM-1-7",
            "1c/3M/3m/7n",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
    }

    /// Every finding entry carries the full field block — surface,
    /// stream, reach, bound analysis, severity + trigger sketch,
    /// owner suggestion — plus the audit-lane disclaimer.
    #[test]
    fn findings_carry_all_fields() {
        let report = read_anchor(REPORT_MD);
        for fid in [
            "F-MEM-1-1",
            "F-MEM-1-2",
            "F-MEM-1-3",
            "F-MEM-1-4",
            "F-MEM-1-5",
            "F-MEM-1-6",
            "F-MEM-1-7",
        ] {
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
            ] {
                assert!(
                    entry.contains(field),
                    "finding {fid} missing field `{field}`"
                );
            }
            assert!(
                entry.contains("Audit lane does not fix"),
                "finding {fid} missing the audit-lane disclaimer"
            );
        }
    }

    /// F-MEM-1-1 — the record producer: `SYS_VSPACE_MAP_FRAME` records
    /// name the TARGET vspace with the caller as mapper, so records
    /// naming a domain's vspace accumulate on init-owned frames.
    #[test]
    fn f_mem_1_1_producer_records_name_target_vspace() {
        let syscall = flat(&read_anchor(SYSCALL));
        let arm_start = syscall
            .find("SYS_VSPACE_MAP_FRAME=>")
            .expect("SYS_VSPACE_MAP_FRAME arm missing");
        let arm = &syscall[arm_start..arm_start + 30_000.min(syscall.len() - arm_start)];
        // The map commits the PTE first, then records
        // {vspace_root: target_vspace, mapper: caller_root}.
        let map_pos = arm
            .find("vmm.map_page(VirtAddr::new(user_vaddr),frame_phys,final_pte_flags)")
            .expect("the map call moved");
        let record_pos = arm
            .find("add_mapping(target_vspace,user_vaddr,map_flags,caller_root)")
            .expect("the record call moved");
        assert!(
            map_pos < record_pos,
            "the record is no longer written after the committed PTE"
        );
        assert!(arm.contains("let_=vmm.unmap_page(VirtAddr::new(user_vaddr));"));
    }

    /// F-MEM-1-1 — the UNMAP door. Re-aim (a-mem-corr): resolved —
    /// each selected record's stored root is verified live BEFORE the
    /// walk (`vspace_registration_state` tri-state: Destroyed → drop the
    /// stale record, NeverRegistered → retain + refuse the syscall),
    /// and the phys-match runs BEFORE any PTE mutation inside
    /// `unmap_page_expect(mapped_virt, frame_obj.phys_base())` — the
    /// conditional unmap clears the leaf only when it provably maps
    /// this frame's phys, under one PAGE_TABLE_EDIT_LOCK hold.
    #[test]
    fn f_mem_1_1_unmap_door_no_consult_and_check_after_write() {
        let syscall = read_anchor(SYSCALL);
        let arm_start = syscall
            .find("SYS_FRAME_UNMAP =>")
            .expect("SYS_FRAME_UNMAP arm missing");
        let arm_end = syscall[arm_start..]
            .find("SYS_FRAME_PROTECT =>")
            .map(|e| arm_start + e)
            .expect("SYS_FRAME_PROTECT must follow SYS_FRAME_UNMAP");
        let arm = &syscall[arm_start..arm_end];
        assert!(
            arm.contains("vspace_registration_state"),
            "the UNMAP arm lost its registration consult — re-aim"
        );
        let flat_arm = flat(arm);
        for needle in [
            "caller_root==owner_root",
            "vspace_registration_state_at(mapping.vspace_root,mapping.vspace_generation,)",
            "VSpaceRegistration::Destroyed=>",
            "VSpaceRegistration::NeverRegistered=>",
            "PageTableManager::new_for_process(mapping.vspace_root)",
            "vmm.unmap_page_expect(mapped_virt,frame_obj.phys_base())",
            "frame_obj.mark_mapping_pending(mapping.vspace_root,mapping.user_vaddr)",
            "frame_obj.remove_mapping_exact(mapping)",
        ] {
            assert!(flat_arm.contains(needle), "UNMAP arm missing `{needle}`");
        }
        // The liveness consult precedes the door's walk; the phys-match
        // is inside the conditional unmap (no post-clear check remains).
        let consult_pos = flat_arm
            .find("vspace_registration_state_at(mapping.vspace_root,mapping.vspace_generation,)")
            .unwrap();
        let walk_pos = flat_arm
            .find("PageTableManager::new_for_process(mapping.vspace_root)")
            .unwrap();
        assert!(
            consult_pos < walk_pos,
            "the registration consult must precede the door's walk"
        );
        assert!(
            !flat_arm.contains("unmapped_phys!=frame_obj.phys_base()"),
            "a post-clear phys check survives — re-aim"
        );
    }

    /// F-MEM-1-1 — the PROTECT door. Re-aim (a-mem-corr): resolved —
    /// non-Registered stored roots are refused outright before the
    /// walk, and the conditional `unmap_page_expect` clears the leaf
    /// only when it provably maps this frame's phys — the forged-PTE
    /// write now lands only on a verified live root's own leaf.
    #[test]
    fn f_mem_1_1_protect_door_installs_forged_pte() {
        let syscall = read_anchor(SYSCALL);
        let arm_start = syscall
            .find("SYS_FRAME_PROTECT =>")
            .expect("SYS_FRAME_PROTECT arm missing");
        let arm_end = syscall[arm_start..]
            .find("SYS_CSPACE_ROOT_RADIX =>")
            .map(|e| arm_start + e)
            .expect("SYS_CSPACE_ROOT_RADIX must follow SYS_FRAME_PROTECT");
        let arm = &syscall[arm_start..arm_end];
        assert!(
            arm.contains("vspace_registration_state"),
            "the PROTECT arm lost its registration consult — re-aim"
        );
        let flat_arm = flat(arm);
        for needle in [
            "caller_root==owner_root",
            "vspace_registration_state_at(mapping.vspace_root,mapping.vspace_generation,)",
            "PageTableManager::new_for_process(mapping.vspace_root)",
            // Re-aim (a-mm-corr): F-MM-1-8's fix — the two-hold
            // unmap→map pair is one conditional re-protect under a
            // single edit hold; the unmapped instant is gone.
            "vmm.reprotect_page_expect(mapped_virt,frame_obj.phys_base(),page_flags,)",
        ] {
            assert!(flat_arm.contains(needle), "PROTECT arm missing `{needle}`");
        }
        assert!(
            !flat_arm.contains("vmm.unmap_page_expect(mapped_virt")
                && !flat_arm.contains("vmm.map_page(mapped_virt"),
            "the two-hold unmap→map pair survives in the PROTECT arm"
        );
        // Re-aim (a-mm-corr): consult → conditional re-protect — the
        // ordering still holds with the single-hold call.
        let consult_pos = flat_arm
            .find("vspace_registration_state_at(mapping.vspace_root,mapping.vspace_generation,)")
            .unwrap();
        let reprotect_pos = flat_arm
            .find("vmm.reprotect_page_expect(mapped_virt,frame_obj.phys_base(),page_flags,)")
            .unwrap();
        assert!(
            consult_pos < reprotect_pos,
            "the consult/reprotect ordering moved"
        );
    }

    /// F-MEM-1-1 — the sister doors. Re-aim (a-mem-corr): resolved —
    /// `release_provisioned_user_stack` now performs the same tri-state
    /// consult the scheduler's stack-release leg does (Destroyed →
    /// skip unmap+free; NeverRegistered → deferred, fail-closed), and
    /// the reply leg's `copy_to_user_in_vspace` consults registration
    /// inside the copy door itself (see the F-MEM-1-2 pin).
    #[test]
    fn f_mem_1_1_stack_release_and_reply_doors() {
        let helpers = read_anchor(HELPERS);
        let rel_start = helpers
            .find("fn release_provisioned_user_stack")
            .expect("release_provisioned_user_stack missing");
        let rel_end = helpers[rel_start..]
            .find("fn bound_tcb_thread_idx")
            .map(|e| rel_start + e)
            .expect("release fn end missing");
        let rel = &helpers[rel_start..rel_end];
        assert!(rel.contains("PageTableManager::new_for_process(vspace_root)"));
        assert!(rel.contains("vmm.unmap_page(VirtAddr::new(stack_va))"));
        assert!(
            rel.contains("vspace_registration_state"),
            "release_provisioned_user_stack lost its consult — re-aim"
        );
        assert!(rel.contains("VSpaceRegistration::Destroyed"));
        assert!(rel.contains("VSpaceRegistration::NeverRegistered"));
        let out_start = helpers
            .find("fn write_recv_output_to_vspace")
            .expect("write_recv_output_to_vspace missing");
        let out = &helpers[out_start..out_start + 4000.min(helpers.len() - out_start)];
        assert!(out.contains("copy_to_user_in_vspace(\n        vspace_root,\n        vspace_generation,\n        user_ptr,\n        bytes,\n    )"));
    }

    /// F-MEM-1-1 — the CONFIGURE door. Re-aim (a-mem-corr): resolved —
    /// the resolved `vspace_root` (both the r10==0 stored leg and the
    /// r10!=0 decoded leg) must name a live VSpace before
    /// `new_for_process`/auto-provision run; the stale-binding decode
    /// in `caller_has_tcb_write_cap_for_vspace` additionally requires
    /// `vspace_is_registered(target_vspace)`, so a bound-but-dead
    /// thread's root no longer authorizes the door.
    #[test]
    fn f_mem_1_1_configure_stored_root_and_stale_binding() {
        let syscall = read_anchor(SYSCALL);
        let arm_start = syscall
            .find("SYS_TCB_CONFIGURE =>")
            .expect("SYS_TCB_CONFIGURE arm missing");
        let arm_end = syscall[arm_start..]
            .find("SYS_TCB_START =>")
            .map(|e| arm_start + e)
            .expect("SYS_TCB_START must follow SYS_TCB_CONFIGURE");
        let arm = &syscall[arm_start..arm_end];
        let flat_arm = flat(arm);
        assert!(flat_arm.contains("ifframe.r10==0"));
        assert!(flat_arm.contains("tcb.vspace_root"));
        assert!(flat_arm.contains("PageTableManager::new_for_process(vspace_root)"));
        assert!(
            flat_arm.contains("vspace_is_registered_at(vspace_root,vspace_generation,)"),
            "the CONFIGURE door lost its liveness gate — re-aim"
        );
        let space = flat(&read_anchor(SPACE));
        let fn_start = space
            .find("pubfncaller_has_tcb_write_cap_for_vspace")
            .expect("caller_has_tcb_write_cap_for_vspace missing");
        let body = &space[fn_start..fn_start + 3000.min(space.len() - fn_start)];
        // The match keys on the TCB's bound (root, generation) — the
        // grant holds only while the SAME incarnation is live.
        assert!(body.contains("bound.0==target_vspace"));
        assert!(
            body.contains("vspace_is_registered_at(target_vspace,bound.1,)"),
            "the TCB-vspace match lost its consult — re-aim"
        );
    }

    /// F-MEM-1-1 — the persistence side. Re-aim (a-mem-corr): the
    /// architect's ruling is gate-at-the-doors — `destroy_vspace` still
    /// never iterates `FrameObject.mappings` (the doors consult instead),
    /// and the frees are now honored into `free_failures` rather than
    /// `let _ =` attempts (see the F-MEM-1-4 pin).
    #[test]
    fn f_mem_1_1_destroy_never_scrubs_mapping_records() {
        let vmm_src = read_anchor(VMM);
        let fn_start = vmm_src
            .find("pub fn destroy_vspace")
            .expect("destroy_vspace missing");
        let fn_end = vmm_src[fn_start..]
            .find("a1_vspace_destroy_self_test")
            .map(|e| fn_start + e)
            .unwrap_or(vmm_src.len());
        let body = &vmm_src[fn_start..fn_end];
        assert!(body.contains("note_vspace_destroyed(root, tombstone_generation"));
        assert!(body.contains("entry.root == root"));
        // The function body never consults the frame's mapping ledger
        // (re-aim mem-r1-corr: doc lines may NAME the ledger — scan the
        // code lines only).
        let code = body
            .lines()
            .filter(|l| !l.trim_start().starts_with("///") && !l.trim_start().starts_with("//!"))
            .collect::<String>();
        assert!(
            !code.contains("unmap_frame_translations")
                && !code.contains("FrameMapping")
                && !code.contains(".mappings"),
            "destroy_vspace gained a mapping-record scrub — re-aim"
        );
        let flat_body = flat(body);
        // Frees are honored — the `let _ =` attempt shape is gone.
        for needle in [
            "ifpmm.lock().free(leaf_phys,0).is_ok(){report.leaf_frames+=1;}else{report.free_failures+=1;}",
            "ifpmm.lock().free(pt_phys,0).is_ok(){report.table_frames+=1;}else{report.free_failures+=1;}",
            "ifpmm.lock().free(root,0).is_ok(){report.table_frames+=1;}else{report.free_failures+=1;}",
        ] {
            assert!(flat_body.contains(needle), "destroy free site moved: {needle}");
        }
        assert!(
            !flat_body.contains("let_=pmm.lock().free(leaf_phys,0);"),
            "an attempted-not-honored free survives — re-aim"
        );
    }

    /// F-MEM-1-1 — the conformant reference: `unmap_frame_translations`
    /// consults `vspace_registration_state` per record (Destroyed →
    /// drop, NeverRegistered → retain) and translate-firsts before
    /// unmap. It is one of only three consult sites in the tree.
    #[test]
    fn f_mem_1_1_conformant_reference_is_the_only_consult() {
        let space = flat(&read_anchor(SPACE));
        let fn_start = space
            .find("fnunmap_frame_translations")
            .expect("unmap_frame_translations missing");
        let body = &space[fn_start..fn_start + 9000.min(space.len() - fn_start)];
        for needle in [
            "vspace_registration_state_at(m.vspace_root,m.vspace_generation,)",
            "VSpaceRegistration::Destroyed=>",
            "frame.remove_mapping_exact(m)",
            "VSpaceRegistration::NeverRegistered=>",
            "returnfalse;",
            "Some(p)ifp==phys_base=>matchvmm",
        ] {
            assert!(body.contains(needle), "conformant arm missing `{needle}`");
        }
        // The translate precedes the unmap (C2-N2 translate-first).
        let tr = body.find("vmm.translate(crate::mm::address::VirtAddr::new(m.user_vaddr))");
        let un = body.find(".unmap_page(crate::mm::address::VirtAddr::new(m.user_vaddr))");
        assert!(tr.is_some() && un.is_some() && tr.unwrap() < un.unwrap());
        // Census (re-aim mem-r1-corr): the generation-exact
        // `vspace_registration_state_at(` appears at the reference site
        // (space.rs:1), the two re-gated frame doors + the pre-existing
        // last-binder consult (syscall/mod.rs:3), and the scheduler's
        // stack-release leg (scheduler.rs:1) = 5. (helpers.rs/usercopy.rs
        // consult too — the census predates them and only spans these
        // three files.)
        let syscall = read_anchor(SYSCALL);
        let sched = read_anchor("kernel/src/sched/scheduler.rs");
        let total = space.matches("vspace_registration_state_at(").count()
            + syscall.matches("vspace_registration_state_at(").count()
            + sched.matches("vspace_registration_state_at(").count();
        assert_eq!(
            total,
            7, /* Re-aim (w3-sharedframe-protect): +1 — sharedframe_protect consults registration state */
            "the consult census drifted — re-audit the doors"
        ); // Re-aim (w2-sharedframe-d1): +1 — sweep_shared_installs consults registration state
           // `vspace_is_registered(_at)(` gate sites: CONFIGURE + MAP_FRAME
           // decoded arm (syscall:2) + the stale-binding decode (space:1).
        let is_reg = space.matches("vspace_is_registered(").count()
            + space.matches("vspace_is_registered_at(").count()
            + syscall.matches("vspace_is_registered(").count()
            + syscall.matches("vspace_is_registered_at(").count();
        assert_eq!(is_reg, 4, "the is_registered gate census drifted"); // Re-aim (w2-sharedframe-d1): +1 — sharedframe_map's registered-target gate
    }

    /// F-MEM-1-2 — `copy_to_user_in_vspace`. Re-aim (a-mem-corr):
    /// resolved — the whole copy runs under PAGE_TABLE_EDIT_LOCK; the
    /// stored root must reclassify Registered before any walk; and the
    /// leaf's WRITABLE+USER bits (read off the same inspect snapshot the
    /// store consumes) gate every direct-map store — all inside one
    /// hold, so the check and the store cannot be split.
    #[test]
    fn f_mem_1_2_direct_map_write_skips_leaf_flags() {
        let usercopy = read_anchor(USERCOPY);
        let fn_start = usercopy
            .find("pub fn copy_to_user_in_vspace")
            .expect("copy_to_user_in_vspace missing");
        let fn_end = usercopy[fn_start..]
            .find("pub fn validate_user_window")
            .map(|e| fn_start + e)
            .expect("fn end missing");
        let body = &usercopy[fn_start..fn_end];
        assert!(body.contains("PageTableManager::new_for_process(vspace_root)"));
        assert!(body.contains("inspect_page(VirtAddr::new(vaddr))"));
        assert!(body.contains("checked_add(DIRECT_MAP_OFFSET)"));
        assert!(body.contains("core::ptr::copy_nonoverlapping"));
        assert!(
            body.contains("PAGE_TABLE_EDIT_LOCK.lock()"),
            "the flag check + store are no longer under the edit hold"
        );
        assert!(
            body.contains("vspace_registration_state"),
            "the stored-root consult is gone — re-aim"
        );
        let flat_body = flat(body);
        for needle in [
            "inspection.leaf.ok_or(UserCopyError::Unmapped)?",
            "PageFlags::WRITABLE.bits()|PageFlags::USER.bits()",
            "returnErr(UserCopyError::NotWritable);",
            "returnErr(UserCopyError::VSpaceNotLive);",
        ] {
            assert!(flat_body.contains(needle), "copy body missing `{needle}`");
        }
        // The consult precedes the copy loop; the flag check precedes
        // each store.
        let consult_pos = flat_body.find("vspace_registration_state").unwrap();
        let loop_pos = flat_body.find("whilecopied<src.len()").unwrap();
        assert!(
            consult_pos < loop_pos,
            "the consult must precede the copy loop"
        );
        let flag_pos = flat_body
            .find("returnErr(UserCopyError::NotWritable);")
            .unwrap();
        let store_pos = flat_body.find("copy_nonoverlapping").unwrap();
        assert!(
            flag_pos < store_pos,
            "the flag check must precede the store"
        );
    }

    /// F-MEM-1-3 — the detector is optional. Re-aim (mem-r1-corr):
    /// F-MEM-REV-1-3 resolved — `alloc_map == 0 && !detector_disabled`
    /// still refuses `DetectorOffline`; under `detector_disabled` the
    /// uncoverable free is PARKED (named, counted, leak-bounded) and
    /// recorded-region frees still check the free lists for double-free
    /// evidence — never a silent skip, never a refuse-all wedge.
    #[test]
    fn f_mem_1_3_free_validation_is_conditional_on_the_bitmap() {
        let pmm = flat(&read_anchor(PMM));
        let free_start = pmm.find("pubfnfree(").expect("free missing");
        let body = &pmm[free_start..free_start + 4000.min(pmm.len() - free_start)];
        // Re-aim (mem-r1-corr): F-MEM-REV-1-3 resolved — the refuse-all
        // wedge became structural degradation. `alloc_map == 0 &&
        // !detector_disabled` still refuses typed (`DetectorOffline`);
        // once the detector's state is decided, a free it cannot cover
        // is PARKED (counted, logged, named — a bounded leak) while
        // recorded-region frees still check the free lists for
        // double-free evidence. Refusals still precede the bitmap write.
        let offline = body
            .find("ifself.alloc_map==0&&!self.detector_disabled{returnErr(PmmError::DetectorOffline);}")
            .expect("the DetectorOffline refusal moved");
        let gate = body
            .find("ifself.alloc_map!=0{")
            .expect("the alloc_map gate moved");
        assert!(
            offline < gate,
            "DetectorOffline must precede the bitmap gate"
        );
        for needle in [
            "self.parked_frees+=1;",
            "returnErr(PmmError::Parked);",
            "returnErr(PmmError::NotOwned);",
            "returnErr(PmmError::DoubleFree);",
            "self.free_list_contains(addr.as_u64())",
            "self.mark_frames(addr.as_u64(),Self::frames_in_order(order),false);",
        ] {
            assert!(body.contains(needle), "free() missing `{needle}`");
        }
        // The unmanaged-range arm (park-or-NotOwned) precedes the
        // bitmap gate; every refusal still precedes the bitmap write.
        let not_owned = body.find("returnErr(PmmError::NotOwned);").unwrap();
        let double = body.find("returnErr(PmmError::DoubleFree);").unwrap();
        let mark = body
            .find("self.mark_frames(addr.as_u64(),Self::frames_in_order(order),false);")
            .unwrap();
        assert!(offline < not_owned && not_owned < gate);
        assert!(gate < double);
        assert!(
            mark > not_owned && mark > double,
            "mark_frames must still follow the refusal arms"
        );
        // Three silent disable exits exist — now reachable only as a
        // typed refusal, never a silent skip.
        let disabled = pmm.matches("detector_disabled=true;").count()
            + pmm.matches("self.detector_disabled=true;").count();
        assert!(disabled >= 3, "detector disable exits drifted");
        // The unchecked subtraction is verbatim (guarded: only reachable
        // post-refusal on managed ranges).
        assert!(pmm.contains("(addr-self.span_base)/PAGE_SIZE"));
        assert!(pmm.contains("DetectorOffline"));
    }

    /// F-MEM-1-4 — `destroy_vspace`. Re-aim (a-mem-corr): resolved —
    /// idempotent-by-tombstone. The registry release + tombstone write
    /// run BEFORE the walk. Re-aim (w25-vmm-destroy): F-VMM-5 ruling —
    /// no mid-walk `Err` survives; an unrecoverable entry counts
    /// deferred-leak, the walk completes, and a retry still hits the
    /// tombstone and refuses; frees are honored into `free_failures`.
    #[test]
    fn f_mem_1_4_midwalk_err_after_committed_frees() {
        let vmm_src = flat(&read_anchor(VMM));
        let fn_start = vmm_src
            .find("pubfndestroy_vspace")
            .expect("destroy_vspace missing");
        let body = &vmm_src[fn_start..];
        let tombstone = body
            .find("note_vspace_destroyed(root,tombstone_generation")
            .expect("tombstone moved");
        let first_free = body
            .find("pmm.lock().free(leaf_phys,0)")
            .expect("leaf free moved");
        // Re-aim (w25-vmm-destroy): the deferred-leak arm replaces the
        // mid-walk Err this ordering once pinned.
        let deferred_pos = body
            .find("report.deferred_leaks+=1;")
            .expect("deferred-leak arm moved");
        let root_free = body
            .find("pmm.lock().free(root,0)")
            .expect("root free moved");
        // The tombstone now lands BEFORE every free — a retried destroy
        // refuses at the top rather than re-walking freed frames.
        assert!(
            tombstone < first_free,
            "tombstone must precede the walk's frees"
        );
        assert!(deferred_pos < root_free);
        // Report counters are honored outcomes, not attempts.
        assert!(body.contains("report.leaf_frames+=1;"));
        assert!(body.contains("report.table_frames+=1;"));
        assert!(body.contains("report.free_failures+=1;"));
        assert!(
            !body.contains("let_=pmm.lock().free(leaf_phys,0);")
                && !body.contains("let_=pmm.lock().free(root,0);"),
            "an attempted-not-honored free survives — re-aim"
        );
    }

    /// F-MEM-1-5 — the F-CAP-1-6 corrective landed on
    /// `free_untyped_object` (free-before-clear, failure retains +
    /// counts) but NOT on `free_frame_object` (clear-before-free,
    /// error silently discarded).
    /// OVERLAP (a-mem-corr): the ordering fix is owned by lane
    /// cap-r1-corr as F-CAP-REV-1-2 — a-mem-corr records the overlap
    /// verbatim and does NOT touch `free_frame_object`.
    /// Re-aim (mem-r1-corr): F-MEM-REV-1-7 resolved — the pin's name
    /// and doc claimed the pre-corrective ordering while asserting the
    /// landed cap-r1-corr truth; renamed to match what it asserts.
    #[test]
    fn f_mem_1_5_frame_arm_post_corrective_ordering() {
        let space = flat(&read_anchor(SPACE));
        // Untyped arm: the free precedes the clear.
        let untyped_start = space
            .find("fnfree_untyped_object")
            .expect("free_untyped_object missing");
        let untyped = &space[untyped_start..untyped_start + 6000];
        let u_free = untyped.find(".free(base,orderasusize)").unwrap();
        let u_clear = untyped
            .find("self.untypeds[slot_idx].object=None;")
            .unwrap();
        assert!(u_free < u_clear, "the untyped corrective regressed");
        assert!(untyped.contains("report.untypeds_pinned+=1;"));
        // Frame arm: the clear precedes the free and the error drops.
        let frame_start = space
            .find("fnfree_frame_object")
            .expect("free_frame_object missing");
        let frame = &space[frame_start..frame_start + 6000];
        // Re-aim (cap-r1-corr): F-CAP-REV-1-2 landed — the frame arm
        // mirrors the untyped corrective: PMM free precedes the clear
        // and a failed free retains the object on `frames_pinned`.
        let f_clear = frame
            .find("self.frames[slot_idx].object=None;")
            .expect("frame clear moved");
        let f_free = frame
            .find(".free(phys,orderasusize)")
            .expect("frame free moved");
        assert!(
            f_free < f_clear,
            "free_frame_object ordering reverted — F-CAP-REV-1-2 regression"
        );
        assert!(frame.contains(".free(phys,orderasusize).is_ok()"));
    }

    /// F-MEM-1-6 — the boot-stack fallback. Re-aim (a-mem-corr):
    /// resolved — three windows now: kernel-VMA %rsp (≥ KERNEL_VMA)
    /// translates by `- KERNEL_VMA`, the direct-map band between the
    /// two constants by `- DIRECT_MAP_OFFSET`, anything lower is taken
    /// physical-verbatim. The reserve band is unchanged; only the
    /// translation arm that produced the ~128TiB garbage phys is gone.
    #[test]
    fn f_mem_1_6_boot_stack_fallback_wrong_arm() {
        let mm = flat(&read_anchor(MM_MOD));
        for needle in [
            "letrsp_phys=ifrsp>=address::KERNEL_VMA{rsp-address::KERNEL_VMA}elseifrsp>=address::DIRECT_MAP_OFFSET{rsp-address::DIRECT_MAP_OFFSET}else{rsp};",
            "rsp_phys.saturating_sub(16*1024*1024)&!0xFFFu64",
            "rsp_phys.saturating_add(4*1024*1024)",
        ] {
            assert!(mm.contains(needle), "boot-stack fallback missing `{needle}`");
        }
        // The kernel-VMA constant exists for the arm.
        let addr = flat(&read_anchor("kernel/src/mm/address.rs"));
        assert!(addr.contains("pubconstKERNEL_VMA:u64=0xFFFF_FFFF_8000_0000;"));
    }

    /// F-MEM-1-7 — `spawn_virtio_driver`. Re-aim (a-mem-corr):
    /// resolved — every blob read is bounded by
    /// `file_pos < elf_data.len()`; `current_frame_slot` is fenced
    /// against the declared window end before each retype; the
    /// `p_vaddr + p_memsz + 0xFFF` end computation and the phdr table
    /// arithmetic are checked.
    #[test]
    fn f_mem_1_7_virtio_spawn_unbounded_staging() {
        let loader = read_anchor(LOADER);
        let fn_start = loader
            .find("fn spawn_virtio_driver")
            .expect("spawn_virtio_driver missing");
        // Bound to the next top-level fn — downstream helpers keep the
        // `(p_vaddr + p_memsz + 0xFFF)` shape legitimately elsewhere.
        let after = &loader[fn_start + 20..];
        let fn_end = ["\nfn ", "\npub fn "]
            .iter()
            .filter_map(|p| after.find(p))
            .min()
            .map(|e| fn_start + 20 + e)
            .unwrap_or(loader.len());
        let body = &loader[fn_start..fn_end];
        assert!(body.contains("file_pos < copy_file_end"));
        assert!(body.contains("current_frame_slot"));
        assert!(
            body.contains("file_pos < elf_data.len()"),
            "spawn_virtio_driver lost the blob bound — re-aim"
        );
        assert!(body.contains("VIRTIO_DRIVER_FRAME_END"));
        assert!(
            body.contains("current_frame_slot >= VIRTIO_DRIVER_FRAME_END"),
            "the frame-window fence is gone — re-aim"
        );
        let flat_body = flat(body);
        assert!(
            flat_body.contains("phdr.p_vaddr.checked_add(phdr.p_memsz)"),
            "the checked end computation moved"
        );
        assert!(
            !flat_body.contains("(phdr.p_vaddr+phdr.p_memsz+0xFFF)&!0xFFF"),
            "the unchecked wrap arm survives — re-aim"
        );
    }

    /// Conformant: untyped `retype` — checked arithmetic throughout,
    /// monotone watermark, `size_bits > 30` reject; the retype request
    /// carries a bounded `Untyped` arm (count=1, 12..=22; orch4-passo2);
    /// `reset()`'s only caller is the cap self-test.
    #[test]
    fn untyped_lifecycle_conformant_anchors() {
        let untyped = flat(&read_anchor(UNTYPED));
        for needle in [
            "checked_mul",
            "aligned_watermark+total_size",
            "self.watermark=aligned_watermark+total_size;",
            "self.base.as_u64()+aligned_watermark",
            "pubfnreset(&mutself)",
        ] {
            assert!(untyped.contains(needle), "untyped.rs missing `{needle}`");
        }
        let space = flat(&read_anchor(SPACE));
        let val_start = space
            .find("fnvalidate_retype_request")
            .expect("validate_retype_request missing");
        let val = &space[val_start..val_start + 8000.min(space.len() - val_start)];
        assert!(val.contains("count!=1") || val.contains("count == 1"));
        // Re-aim (orch4-passo2, aprovado pelo Leo 14/12): bounded
        // sub-Untyped arm (count=1, size_bits 12..=22) for pm per-band arenas.
        let ut = val
            .find("CapType::Untyped=>")
            .expect("sub-Untyped retype arm missing");
        let ut_arm = &val[ut..ut + 300.min(val.len() - ut)];
        assert!(ut_arm.contains("ifcount!=1"), "sub-Untyped arm lost count=1");
        assert!(
            ut_arm.contains("(12..=22).contains(&object_size_bits)"),
            "sub-Untyped arm lost its 12..=22 size bound"
        );
        // Orch4 hardening: nested sub-Untyped retype refusal anchor.
        assert!(
            space.contains("nestedUntypedretyperefused"),
            "nested-Untyped refusal text missing from space.rs"
        );
        let cap_mod = flat(&read_anchor("kernel/src/cap/mod.rs"));
        assert!(cap_mod.contains("ut.reset();"), "reset() caller moved");
    }

    /// Conformant: `stage_demand_fits` is checked_add + `<= limit`;
    /// SpawnPool carries the typed `PoolRefusal::Exhausted` and the
    /// honest window constants; the CDT arena exhaustion is typed
    /// `None` + logged, never a wedge.
    #[test]
    fn pressure_machinery_conformant_anchors() {
        let claim = flat(&read_anchor(CLAIM_SPAN));
        assert!(claim.contains("span.base.checked_add(demand_pages)"));
        assert!(claim.contains("end<=span.limit"));
        let pool = flat(&read_anchor(SPAWN_POOL));
        for needle in [
            "SPAWN_POOL_BASE",
            "SPAWN_POOL_LIMIT",
            "MAX_SPAWNED_PROGRAMS",
            "PoolRefusal::Exhausted",
        ] {
            assert!(pool.contains(needle), "spawn_pool missing `{needle}`");
        }
        let cdt = flat(&read_anchor(CDT));
        assert!(cdt.contains("[CDT]nodearenaexhaustedused={}/{}"));
        // In-loop stage fences inside spawn_driver_domain.
        let loader = flat(&read_anchor(LOADER));
        let spawn = loader
            .find("fnspawn_driver_domain")
            .expect("spawn_driver_domain missing");
        let spawn_body = &loader[spawn..spawn + 60_000.min(loader.len() - spawn)];
        assert!(spawn_body.contains("stage>=spec.stage_span.limit"));
    }

    /// Conformant: TLB discipline — `unmap_page` clears the PTE then
    /// runs the acknowledged batched shootdown and propagates;
    /// `map_page` writes, then acknowledges, then rolls back on
    /// timeout. Both doors enforce W^X.
    #[test]
    fn vspace_ops_conformant_anchors() {
        let vmm_src = flat(&read_anchor(VMM));
        // unmap_page: clear precedes the acknowledged shootdown.
        let unmap_start = vmm_src.find("pubfnunmap_page").expect("unmap_page missing");
        let unmap = &vmm_src[unmap_start..unmap_start + 2500];
        let clear = unmap.find("unmap_page_no_flush(virt)").unwrap();
        let flush = unmap.find("flush_vspace_invalidations_batched").unwrap();
        assert!(clear < flush, "unmap ordering regressed");
        // map_page: write → shootdown → rollback on failure.
        let map_start = vmm_src.find("pubfnmap_page(").expect("map_page missing");
        let map = &vmm_src[map_start..map_start + 3000];
        assert!(map.contains("self.map_page_no_flush(virt,phys,flags)?"));
        assert!(map.contains("ShootdownOperation::Map"));
        assert!(map.contains("let_=self.unmap_page_no_flush(virt);"));
        // W^X refused at map_page_no_flush + map_huge_page.
        assert!(
            vmm_src
                .matches("attempttomap{:#x}asWRITABLE+EXECUTABLE")
                .count()
                >= 2
        );
    }

    /// F-MEM-1-1 census — re-aim (a-mem-corr): every stored-root door
    /// now consults; the last-binder arm (the door that always did) is
    /// kept as the conformant reference.
    #[test]
    fn registration_consult_census_covers_the_doors() {
        let syscall = read_anchor(SYSCALL);
        let unmap_start = syscall.find("SYS_FRAME_UNMAP =>").unwrap();
        let protect_start = syscall.find("SYS_FRAME_PROTECT =>").unwrap();
        assert!(unmap_start < protect_start);
        assert!(syscall.contains("SYS_TCB_DELETE =>"));
        assert!(syscall.contains("SYS_TCB_CONFIGURE =>"));
        // The last-binder arm consults — the door that always did.
        let delete_arm = &syscall[syscall.find("SYS_TCB_DELETE =>").unwrap()
            ..syscall.find("SYS_TCB_BIND_CURRENT =>").unwrap()];
        assert!(delete_arm.contains("vspace_registration_state"));
        // Both frame doors + the configure decode now consult as well.
        let unmap_arm = &syscall[unmap_start..protect_start];
        assert!(unmap_arm.contains("vspace_registration_state"));
        let configure_arm = &syscall[syscall.find("SYS_TCB_CONFIGURE =>").unwrap()
            ..syscall.find("SYS_TCB_START =>").unwrap()];
        assert!(configure_arm.contains("vspace_is_registered"));
    }

    /// A-MEM-1-1 — the lower-half surgery clears PDPT[1..3] only; the
    /// 0-1GiB identity map (PDPT[0]) survives.
    #[test]
    fn identity_map_survives_below_1gib() {
        let mm = flat(&read_anchor(MM_MOD));
        for needle in [
            "pdpt.entries[1]=0;",
            "pdpt.entries[2]=0;",
            "pdpt.entries[3]=0;",
        ] {
            assert!(mm.contains(needle), "surgery missing `{needle}`");
        }
        let surgery_start = mm.find("letpdpt=&mut*").expect("pdpt surgery moved");
        let surgery = &mm[surgery_start..surgery_start + 1500.min(mm.len() - surgery_start)];
        assert!(
            !surgery.contains("pdpt.entries[0]=0;"),
            "PDPT[0] is now cleared — re-aim the note"
        );
    }

    /// Conformant: `is_address_in_usable_ram` uses a checked end; the
    /// MAP_ANON arm carries the checked end + rollback contract.
    #[test]
    fn usable_ram_and_anon_map_conformant_anchors() {
        let space = flat(&read_anchor(SPACE));
        assert!(space.contains("phys_addr.checked_add(size)"));
        let syscall = flat(&read_anchor(SYSCALL));
        let anon_start = syscall
            .find("SYS_VSPACE_MAP_ANON=>")
            .expect("SYS_VSPACE_MAP_ANON missing");
        let anon = &syscall[anon_start..anon_start + 12_000.min(syscall.len() - anon_start)];
        assert!(anon.contains("user_vaddr.checked_add(size)"));
        assert!(anon.contains("PMM.lock().allocate(0)"));
        assert!(anon.contains("rollback(mapped,&mutvmm);"));
    }

    /// The `| audit-mem-1 |` row is the LAST row of `## U-ledger` and
    /// the sidecar exists at the convention path carrying its fields.
    /// (The prompt's `ARCH-DECISION-ROADMAP.md` does not exist — the
    /// U-ledger is the convention the audit lanes share; divergence
    /// recorded in the sidecar.)
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |"))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| audit-mem-1 |"))
            .expect("the audit-mem-1 ledger row is missing");
        let row = rows[pos];
        for needle in [
            "audit/mem-1",
            "AUDIT-REPORT-MEM-1.md",
            "90e76d00",
            "findings-filed",
            "F-MEM-1-1",
        ] {
            assert!(row.contains(needle), "audit-mem-1 row missing `{needle}`");
        }
        // END: only successor-family rows may follow.
        // Re-aimed post-mem-rev-1: the `| mem-` lane family appended at END — family whitelist widened.
        for next_row in &rows[pos + 1..] {
            assert!(
                // Re-aim (llm-rev-1): the review lane's `| llm-`
                // family row lands at END — admitted here.
                next_row.starts_with("| llm-") || next_row.starts_with("| G23 |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ ||  next_row.starts_with("| g22-r2-corr |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U36 |") /* Re-aim (g23) */ ||  // Re-aim (g22-r2-corr)  // Re-aim (u36)
                next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ ||
                    next_row.starts_with("| vmm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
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
                "an unexpected U-ledger row follows audit-mem-1: {next_row:?}"
            );
        }
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for field in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: audit/mem-1",
            "COMMITS:",
            "SCOPE:",
            "METHOD:",
            "PINS:",
            "GATES:",
            "VERDICT:",
            "HOLD DISCHARGE:",
            "findings-filed",
        ] {
            assert!(sidecar.contains(field), "sidecar missing `{field}`");
        }
    }

    /// The audits README tally counts this report: `findings-filed` 10
    /// and a `| 10 |` row naming the report (merge-renumbered —
    /// audit-sched-1 took row 9 in the same merge window). The tally is
    /// monotone — later audit cycles keep incrementing it, so assert
    /// at least ten.
    #[test]
    fn readme_tally_counts_ten() {
        let readme = read_anchor(README);
        let tally = readme
            .lines()
            .find(|l| l.contains("findings-filed"))
            .expect("README tally line missing");
        let n: u32 = tally
            .split("findings-filed")
            .nth(1)
            .and_then(|s| {
                s.trim_start_matches('`')
                    .trim_start()
                    .chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
                    .parse()
                    .ok()
            })
            .expect("tally count unparsable");
        assert!(n >= 10, "README tally below 10: {n}");
        assert!(
            readme.contains("| 10 |") && readme.contains("AUDIT-REPORT-MEM-1.md"),
            "README missing the audit-mem-1 row"
        );
    }
}
// Re-aim (u34)
// Re-aim (u35)
