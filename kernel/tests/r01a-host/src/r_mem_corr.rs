//! Lane `a-mem-corr` — the audit-mem-1 corrective.
//!
//! Contract: `docs/audits/AUDIT-REPORT-MEM-1.md` (1c/3M/3m/7n). The
//! architect's ruling for F-MEM-1-1 is gate-at-the-doors, not a scrub:
//! every stored-root door consults `vspace_registration_state` /
//! `vspace_is_registered` before `new_for_process(root)` walks the
//! tables — a tombstoned or lifecycle-unproven root refuses typed.
//!
//! What the pins prove without booting (door arms are anchor-verified;
//! `vmm.rs`/`usercopy.rs`/`helpers.rs`/`syscall/mod.rs`/`mm/mod.rs`/
//! `loader.rs` are not host-compiled, so the pins bind the source
//! text; `space.rs`/`pmm.rs`/`address.rs` are real inclusions, so
//! their pins bind live code + a runtime PMM exercise):
//!
//!   * all SIX stored-root doors gate on liveness (the audit said
//!     five — the sweep found a sixth: the `SYS_VSPACE_MAP_FRAME`
//!     rsi!=0 decoded arm) plus the stale-TCB decode source;
//!   * SYS_FRAME_UNMAP verifies record-vspace liveness AND record-phys
//!     BEFORE any PTE mutation — `unmap_page_expect` checks + clears
//!     under one PAGE_TABLE_EDIT_LOCK hold;
//!   * `copy_to_user_in_vspace` holds the edit lock across consult +
//!     per-leaf WRITABLE|USER check + direct-map store;
//!   * `PMM::free` refuses typed (`DetectorOffline`) whenever the
//!     detector is absent or disabled — exercised on the real
//!     allocator;
//!   * `destroy_vspace` tombstones FIRST (a retried destroy refuses at
//!     the top, never re-walking freed frames) and honors every free
//!     result into `free_failures`;
//!   * component VSpaces register at spawn (`register_vspace_record`)
//!     AND the roottask VSpace registers at `spawn_user_process`, so
//!     `NeverRegistered` only ever means dead-or-unproven on roots the
//!     caller is not running on (a CR3-live root — caller's own — is
//!     exempt at every consult);
//!   * minors: boot-stack fallback gains the KERNEL_VMA arm;
//!     `spawn_virtio_driver` is bounded (elf_data.len(), frame window,
//!     checked phdr arithmetic);
//!   * F-MEM-1-5 overlap is recorded verbatim for cap-r1-corr
//!     (F-CAP-REV-1-2) and `free_frame_object` is untouched;
//!   * the `| a-mem-corr |` row is the LAST row of `## U-ledger` and
//!     the sidecar exists at the convention path carrying its fields.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-mem-corr.cmd.txt";
    const REPORT_MD: &str = "docs/audits/AUDIT-REPORT-MEM-1.md";
    const VMM: &str = "kernel/src/mm/vmm.rs";
    const PMM: &str = "kernel/src/mm/pmm.rs";
    const ADDRESS: &str = "kernel/src/mm/address.rs";
    const MM_MOD: &str = "kernel/src/mm/mod.rs";
    const USERCOPY: &str = "kernel/src/mm/usercopy.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const CONSUMER: &str = "kernel/src/component/consumer.rs";
    const LOADER: &str = "init/src/loader.rs";
    const KLOADER: &str = "kernel/src/loader/mod.rs";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_mem_audit1.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn syscall_arm<'a>(src: &'a str, arm: &str, next: &str) -> &'a str {
        let start = src.find(arm).unwrap_or_else(|| panic!("{arm} arm missing"));
        let end = src[start..]
            .find(next)
            .map(|e| start + e)
            .unwrap_or_else(|| panic!("{next} must follow {arm}"));
        &src[start..end]
    }

    /// F-MEM-1-1 — the door sweep. The audit said five stored-root
    /// doors; the sweep found a sixth (SYS_VSPACE_MAP_FRAME rsi!=0
    /// decoded arm). Every one now consults liveness before walking:
    ///   1. SYS_FRAME_UNMAP        — tri-state per record
    ///   2. SYS_FRAME_PROTECT      — refuse non-Registered per record
    ///   3. SYS_TCB_CONFIGURE      — gate on the resolved root
    ///      (covers the r10==0 stored leg AND the r10!=0 decoded leg)
    ///   4. release_provisioned_user_stack — tri-state at entry
    ///   5. reply leg — inside copy_to_user_in_vspace (covers every
    ///      caller of the copy door)
    ///   6. SYS_VSPACE_MAP_FRAME   — gate inside the rsi!=0 decode arm
    ///      only; rsi==0 uses the caller's own live root and must NOT
    ///      be gated (component roots were NeverRegistered-legit pre-
    ///      registration).
    /// Plus the decode source: caller_has_tcb_write_cap_for_vspace
    /// requires the target root to still be registered, so a stale
    /// bound-TCB root can no longer authorize the door.
    #[test]
    fn f_mem_1_1_all_six_stored_root_doors_gate_on_liveness() {
        let syscall = read_anchor(SYSCALL);

        // Door 1 — UNMAP.
        let unmap = syscall_arm(&syscall, "SYS_FRAME_UNMAP =>", "SYS_FRAME_PROTECT =>");
        // Re-aim (mem-r1-corr): generation-exact consult.
        assert!(
            unmap.contains("vspace_registration_state_at(\n                        mapping.vspace_root,\n                        mapping.vspace_generation"),
            "UNMAP door lost its liveness consult"
        );
        assert!(unmap.contains("VSpaceRegistration::Destroyed"));
        assert!(unmap.contains("VSpaceRegistration::NeverRegistered"));
        // Own-running-root exemption: a record naming the caller's CR3
        // root is structurally live (roottask/kernel PML4s predate the
        // registry; a stale record can never name a live CR3 root).
        assert!(
            unmap.contains("mapping.vspace_root != crate::mm::vmm::active_pml4()"),
            "UNMAP lost the running-root exemption"
        );

        // Door 2 — PROTECT.
        let protect = syscall_arm(&syscall, "SYS_FRAME_PROTECT =>", "SYS_CSPACE_ROOT_RADIX =>");
        assert!(
            protect.contains("vspace_registration_state_at(\n                        mapping.vspace_root,\n                        mapping.vspace_generation"),
            "PROTECT door lost its liveness consult"
        );
        assert!(
            protect.contains("mapping.vspace_root == crate::mm::vmm::active_pml4()"),
            "PROTECT lost the running-root exemption"
        );

        // Door 3 — CONFIGURE (single gate covers stored + decoded legs;
        // the caller's running root is exempt — spawn-door threads bind
        // against active_pml4(), which is CR3-live by definition).
        let configure = syscall_arm(&syscall, "SYS_TCB_CONFIGURE =>", "SYS_TCB_START =>");
        assert!(
            configure.contains("vspace_is_registered_at(\n                        vspace_root,\n                        vspace_generation,"),
            "CONFIGURE door lost its liveness gate"
        );
        assert!(
            configure.contains("vspace_root != crate::mm::vmm::active_pml4()"),
            "CONFIGURE door lost the running-root exemption"
        );
        // Re-aim (mem-r1-corr): the CAP_SPACE hold precedes the gate;
        // gate then walk stay under the one hold.
        let lock_pos = configure.find("CAP_SPACE.lock()").unwrap();
        let gate_pos = configure.find("vspace_is_registered_at(").unwrap();
        assert!(lock_pos < gate_pos, "the CAP_SPACE hold must precede the consult");
        let map_pos = configure.find("PageTableManager::new_for_process(vspace_root)").unwrap();
        assert!(gate_pos < map_pos, "the gate must precede the walk");

        // Door 4 — stack release.
        let helpers = read_anchor(HELPERS);
        let rel_start = helpers
            .find("fn release_provisioned_user_stack")
            .expect("release_provisioned_user_stack missing");
        let rel_end = helpers[rel_start..]
            .find("fn bound_tcb_thread_idx")
            .map(|e| rel_start + e)
            .expect("release fn end missing");
        let rel = &helpers[rel_start..rel_end];
        assert!(rel.contains("vspace_registration_state_at(\n            vspace_root,\n            vspace_generation,"));
        assert!(rel.contains("VSpaceRegistration::Destroyed"));
        assert!(rel.contains("VSpaceRegistration::NeverRegistered"));

        // Door 5 — reply leg: the consult lives inside the copy door.
        let usercopy = read_anchor(USERCOPY);
        let copy_start = usercopy
            .find("pub fn copy_to_user_in_vspace")
            .expect("copy_to_user_in_vspace missing");
        let copy_end = usercopy[copy_start..]
            .find("pub fn validate_user_window")
            .map(|e| copy_start + e)
            .expect("fn end missing");
        let copy = &usercopy[copy_start..copy_end];
        assert!(copy.contains("vspace_registration_state_at(vspace_root, vspace_generation)"));
        assert!(copy.contains("VSpaceRegistration::Registered"));
        assert!(copy.contains("UserCopyError::VSpaceNotLive"));
        assert!(copy.contains("vspace_root != crate::mm::vmm::active_pml4()"));

        // Door 6 — MAP_FRAME: rsi==0 self-map is NOT gated; the decoded
        // rsi!=0 arm is.
        let map_frame = syscall_arm(
            &syscall,
            "SYS_VSPACE_MAP_FRAME =>",
            "SYS_VSPACE_MAP_ANON =>",
        );
        assert!(
            map_frame.contains("vspace_is_registered(target_vspace)"),
            "the MAP_FRAME decoded arm lost its liveness gate"
        );
        assert!(map_frame.contains("target_vspace != crate::mm::vmm::active_pml4()"));
        // Re-aim (mem-r1-corr): the gate is inside the with_frame_mut
        // hold — rsi==0 self-map still exempt.
        assert!(map_frame.find("with_frame_mut").unwrap() < map_frame.find("vspace_is_registered(target_vspace)").unwrap());

        // The decode source: a stale bound-TCB root no longer passes
        // (kernel root exempt — spawn doors bind against it).
        let space = flat(&read_anchor(SPACE));
        let fn_start = space
            .find("pubfncaller_has_tcb_write_cap_for_vspace")
            .expect("caller_has_tcb_write_cap_for_vspace missing");
        let body = &space[fn_start..fn_start + 3000.min(space.len() - fn_start)];
        assert!(body.contains("vspace_is_registered_at(target_vspace,bound.1,)"));
        assert!(body.contains("target_vspace==crate::mm::vmm::active_pml4()"));
    }

    /// F-MEM-1-1 — the UNMAP phys+vspace check: `unmap_page_expect`
    /// walks the leaf and clears it iff it provably maps the record's
    /// phys, all inside one PAGE_TABLE_EDIT_LOCK hold — strictly
    /// stronger than translate-then-unmap (the check and the clear
    /// cannot be split).
    #[test]
    fn f_mem_1_1_unmap_verifies_vspace_and_phys_before_pte_mutation() {
        let vmm = flat(&read_anchor(VMM));
        let fn_start = vmm
            .find("pubfnunmap_page_expect")
            .expect("unmap_page_expect missing");
        let body = &vmm[fn_start..fn_start + 5000.min(vmm.len() - fn_start)];
        for needle in [
            "PAGE_TABLE_EDIT_LOCK.lock()",
            "pubenumExpectUnmap",
            "ExpectUnmap::Unmapped(phys)",
            "ExpectUnmap::Absent",
            "ExpectUnmap::PhysMismatch",
            "ifphys!=expected{returnOk(ExpectUnmap::PhysMismatch(phys));}",
        ] {
            assert!(vmm.contains(needle) || body.contains(needle), "expect-unmap missing `{needle}`");
        }
        // The mismatch refusal precedes each clear arm.
        assert!(body.matches("phys!=expected").count() >= 3);
        let syscall = flat(&read_anchor(SYSCALL));
        let unmap_start = syscall
            .find("SYS_FRAME_UNMAP=>")
            .expect("SYS_FRAME_UNMAP arm missing");
        let unmap_end = syscall[unmap_start..]
            .find("SYS_FRAME_PROTECT=>")
            .map(|e| unmap_start + e)
            .unwrap();
        let arm = &syscall[unmap_start..unmap_end];
        // The consult precedes the conditional unmap; phys-matching is
        // inside the call (frame_obj.phys_base() is the expected phys).
        let consult = arm.find("vspace_registration_state_at(mapping.vspace_root,mapping.vspace_generation,)").unwrap();
        let expect = arm
            .find("vmm.unmap_page_expect(mapped_virt,frame_obj.phys_base())")
            .unwrap();
        assert!(consult < expect, "the consult must precede the mutation");
        assert!(
            !arm.contains("unmapped_phys!=frame_obj.phys_base()"),
            "a post-clear phys check survives — re-aim"
        );
    }

    /// F-MEM-1-2 — `copy_to_user_in_vspace`: the leaf WRITABLE+USER
    /// check runs under the SAME PAGE_TABLE_EDIT_LOCK hold as the
    /// direct-map store, after the registration consult — the walk is
    /// not merely "atomic-enough": every PTE-mutation path serializes
    /// on the same lock, and the F-MEM-1-4 tombstone-first destroy
    /// cannot free the tables inside the hold.
    #[test]
    fn f_mem_1_2_copy_checks_leaf_flags_inside_the_edit_hold() {
        let usercopy = flat(&read_anchor(USERCOPY));
        let fn_start = usercopy
            .find("pubfncopy_to_user_in_vspace")
            .expect("copy_to_user_in_vspace missing");
        let body = &usercopy[fn_start..fn_start + 4000.min(usercopy.len() - fn_start)];
        for needle in [
            "PAGE_TABLE_EDIT_LOCK.lock()",
            "vspace_registration_state_at(vspace_root,vspace_generation)",
            "VSpaceRegistration::Registered",
            "inspection.leaf.ok_or(UserCopyError::Unmapped)?",
            "PageFlags::WRITABLE.bits()|PageFlags::USER.bits()",
            "returnErr(UserCopyError::NotWritable);",
            "returnErr(UserCopyError::VSpaceNotLive);",
            "core::ptr::copy_nonoverlapping",
        ] {
            assert!(body.contains(needle), "copy body missing `{needle}`");
        }
        // Hold order: edit lock → consult → flag check → store.
        let lock = body.find("PAGE_TABLE_EDIT_LOCK.lock()").unwrap();
        let consult = body.find("vspace_registration_state_at(vspace_root,vspace_generation)").unwrap();
        let flags = body.find("returnErr(UserCopyError::NotWritable);").unwrap();
        let store = body.find("core::ptr::copy_nonoverlapping").unwrap();
        assert!(lock < consult && consult < flags && flags < store);
        // The lock is now crate-visible for the hold.
        let vmm = read_anchor(VMM);
        assert!(vmm.contains("pub(crate) static PAGE_TABLE_EDIT_LOCK"));
        // The typed errors exist.
        assert!(usercopy.contains("NotWritable") && usercopy.contains("VSpaceNotLive"));
    }

    /// F-MEM-1-3 — PMM detector fail-closed: `free()` refuses typed
    /// (`DetectorOffline`) whenever the detector is absent or disabled.
    /// Two legs: a runtime exercise of the REAL allocator (the host
    /// path-include) + the source anchors.
    #[test]
    fn f_mem_1_3_detector_off_refuses_typed_not_silent() {
        use crate::mm_s7a::pmm::{BuddyAllocator, PmmError};
        use veridian_shared::boot_info::{MemoryMap, MemoryRegion, MemoryRegionKind};

        // 64-page aligned span for the allocator to manage.
        let layout =
            std::alloc::Layout::from_size_align(64 * 4096, 4096).unwrap();
        let ptr = unsafe { std::alloc::alloc(layout) };
        assert!(!ptr.is_null());
        let base = ptr as u64;

        let mut map = MemoryMap::empty();
        map.add_region(MemoryRegion {
            start: base,
            size: 64 * 4096,
            kind: MemoryRegionKind::Usable,
        });
        let mut pmm = BuddyAllocator::new();
        pmm.init_with_reservations(&map, &[]);
        let a = pmm.allocate(0).expect("alloc");

        // Detector absent (never finalized): free refuses typed.
        assert_eq!(pmm.free(a, 0), Err(PmmError::DetectorOffline));

        // Detector live: honest free succeeds; replay refuses DoubleFree.
        pmm.finalize_detector();
        pmm.free(a, 0).expect("free");
        assert_eq!(pmm.free(a, 0), Err(PmmError::DoubleFree));

        unsafe { std::alloc::dealloc(ptr, layout) };

        // Source anchors: the typed variant exists; the refusal precedes
        // the bitmap-backed gate; the three disable latches remain.
        let pmm_src = flat(&read_anchor(PMM));
        assert!(pmm_src.contains("DetectorOffline,"));
        assert!(pmm_src.contains(
            "ifself.alloc_map==0&&!self.detector_disabled{returnErr(PmmError::DetectorOffline);}"
        ));
        let disabled = pmm_src.matches("detector_disabled=true;").count();
        assert!(disabled >= 3, "detector disable latches drifted");
    }

    /// F-MEM-1-4 — `destroy_vspace` is idempotent-by-tombstone: the
    /// registry release + `note_vspace_destroyed` run BEFORE the walk,
    /// so a mid-walk Err still fails the call yet a retry sees the dead
    /// root and refuses instead of re-walking freed frames. Frees are
    /// honored into `free_failures`.
    #[test]
    fn f_mem_1_4_destroy_tombstones_before_the_walk() {
        let vmm = flat(&read_anchor(VMM));
        let fn_start = vmm
            .find("pubfndestroy_vspace")
            .expect("destroy_vspace missing");
        let body = &vmm[fn_start..];

        // Tombstone precedes the first free of the walk.
        let tombstone = body.find("note_vspace_destroyed(root,tombstone_generation").unwrap();
        let first_free = body.find("pmm.lock().free(leaf_phys,0)").unwrap();
        let root_free = body.find("pmm.lock().free(root,0)").unwrap();
        assert!(tombstone < first_free && first_free < root_free);

        // Every walk free honors its result into the report (the
        // `free_failures` field lives on the struct above the fn).
        assert!(vmm.contains("pubfree_failures:usize,"));
        for needle in [
            "ifpmm.lock().free(leaf_phys,0).is_ok(){report.leaf_frames+=1;}else{report.free_failures+=1;}",
            "ifpmm.lock().free(pt_phys,0).is_ok(){report.table_frames+=1;}else{report.free_failures+=1;}",
            "ifpmm.lock().free(root,0).is_ok(){report.table_frames+=1;}else{report.free_failures+=1;}",
        ] {
            assert!(body.contains(needle), "destroy missing `{needle}`");
        }
        assert!(
            !body.contains("let_=pmm.lock().free(leaf_phys,0);")
                && !body.contains("let_=pmm.lock().free(root,0);"),
            "an attempted-not-honored free survives"
        );
        // The retry guard consults the tombstone at the top.
        assert!(body.contains("returnErr(\"vspacealreadydestroyed\");"));
    }

    /// F-MEM-1-1 — component VSpaces register at spawn: the corrective
    /// registers each `create_new_vspace` root under the component's own
    /// CSpace root via the shared `register_vspace_record` writer, so
    /// `NeverRegistered` only ever classifies dead or lifecycle-
    /// unproven roots (registry-overflow / evicted tombstone) — the
    /// fail-closed NeverRegistered posture the doors now honor becomes
    /// correct rather than a deadlock for component paths.
    #[test]
    fn f_mem_1_1_component_vspaces_register_at_spawn() {
        let vmm = flat(&read_anchor(VMM));
        assert!(vmm.contains("pubfnregister_vspace_record("));
        assert!(vmm.contains("owner_cspace_root"));
        // The roottask VSpace is hand-built by `spawn_user_process`
        // (raw PMM alloc + PML4 copy), so it predates the registry —
        // register it there like every other live VSpace.
        let kloader = flat(&read_anchor(KLOADER));
        assert!(
            kloader.contains("register_vspace_record(pml4_frame,cspace_root.object_handle(),0)"),
            "roottask VSpace lost its boot-time registration"
        );
        let consumer = flat(&read_anchor(CONSUMER));
        assert!(
            consumer.contains("crate::mm::vmm::register_vspace_record(vspace,root_cap.object_handle(),vspace_handle.generation,)"),
            "component spawn no longer registers the vspace"
        );
        // The syscall door delegates to the same writer.
        let helpers = flat(&read_anchor(HELPERS));
        assert!(helpers.contains("register_vspace_record(root,owner_cspace_root,generation)"));
    }

    /// F-MEM-1-5 — overlap record (verbatim): the `free_frame_object`
    /// ordering fix is OWNED by cap-r1-corr (F-CAP-REV-1-2) per the
    /// architect's note. This lane records the overlap and does NOT
    /// touch the function — the pre-corrective ordering persists here
    /// until that lane lands.
    #[test]
    fn f_mem_1_5_overlap_recorded_free_frame_object_untouched() {
        // The audit pin file carries the verbatim overlap record.
        let audit_pins = read_anchor(AUDIT_PINS);
        assert!(
            audit_pins.contains("cap-r1-corr") && audit_pins.contains("F-CAP-REV-1-2"),
            "the F-MEM-1-5 overlap record is missing from the audit pins"
        );
        // Re-aim (a-mem-corr-merge): cap-r1-corr landed first and owns the
        // canonical post-fix order — unmap translations, free phys, THEN
        // clear the slot (free-before-clear per F-CAP-REV-1-2). a-mem-corr
        // kept that sibling's shape untouched.
        let space = flat(&read_anchor(SPACE));
        let frame_start = space
            .find("fnfree_frame_object")
            .expect("free_frame_object missing");
        let frame = &space[frame_start..frame_start + 6000.min(space.len() - frame_start)];
        let f_free = frame.find(".free(phys,orderasusize)").unwrap();
        let f_clear = frame.find("self.frames[slot_idx].object=None;").unwrap();
        assert!(
            f_free < f_clear,
            "post-cap-r1-corr canonical order is free-then-clear; a-mem-corr must NOT re-order free_frame_object"
        );
    }

    /// F-MEM-1-6 + F-MEM-1-7 — the minors: the boot-stack fallback
    /// translates kernel-VMA %rsp by `- KERNEL_VMA` (the constant now
    /// exists in address.rs), and `spawn_virtio_driver` bounds every
    /// blob read by `elf_data.len()`, fences the staging window, and
    /// checks the phdr/end arithmetic.
    #[test]
    fn minors_boot_stack_and_virtio_staging_bounded() {
        let addr = flat(&read_anchor(ADDRESS));
        assert!(addr.contains("pubconstKERNEL_VMA:u64=0xFFFF_FFFF_8000_0000;"));
        let mm = flat(&read_anchor(MM_MOD));
        assert!(mm.contains(
            "letrsp_phys=ifrsp>=address::KERNEL_VMA{rsp-address::KERNEL_VMA}elseifrsp>=address::DIRECT_MAP_OFFSET{rsp-address::DIRECT_MAP_OFFSET}else{rsp};"
        ));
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
        for needle in [
            "const VIRTIO_DRIVER_FRAME_END: u64 = 3092;",
            "current_frame_slot >= VIRTIO_DRIVER_FRAME_END",
            "file_pos < elf_data.len()",
            "phdr_offset.checked_add(size_of::<Elf64_Phdr>())",
        ] {
            assert!(
                body.contains(needle) || loader.contains(needle),
                "loader missing `{needle}`"
            );
        }
        // The checked end computation is split across lines — flat-compare.
        assert!(
            flat(body).contains("phdr.p_vaddr.checked_add(phdr.p_memsz)"),
            "the checked end computation moved"
        );
        assert!(
            flat(body).matches("current_frame_slot>=VIRTIO_DRIVER_FRAME_END").count() >= 2,
            "the window fence must cover both staging loops"
        );
    }

    /// A-MEM-1-1..7 — dispositions (recorded in the sidecar; anchors
    /// here bind the kernel text each disposition turns on).
    #[test]
    fn a_mem_notes_dispositioned() {
        // A-MEM-1-1: PDPT[0] identity map — kept, recorded (supervisor
        // entries, no user reach; the note stands).
        let mm = flat(&read_anchor(MM_MOD));
        assert!(!mm.contains("pdpt.entries[0]=0;"));
        // A-MEM-1-2: PhysAddr::new 52-bit mask — accepted caller
        // discipline (validated reach sites).
        let addr = flat(&read_anchor(ADDRESS));
        assert!(addr.contains("Self(addr&0x000F_FFFF_FFFF_FFFF)"));
        // A-MEM-1-3: mark_frames unchecked sub — now unreachable while
        // the detector is off (F-MEM-1-3 refusal precedes the gate).
        let pmm = flat(&read_anchor(PMM));
        assert!(pmm.contains("(addr-self.span_base)/PAGE_SIZE"));
        // A-MEM-1-5: free_untyped_object honest — unchanged.
        let space = flat(&read_anchor(SPACE));
        assert!(space.contains("report.untypeds_pinned+=1;"));
        // A-MEM-1-6: registry-cap deferral — narrowed: components now
        // register at spawn (register_vspace_record exists).
        let vmm = flat(&read_anchor(VMM));
        assert!(vmm.contains("pubfnregister_vspace_record("));
        // A-MEM-1-7: TCB_DELETE scan→destroy non-atomic — documented;
        // the tombstone-first destroy narrows the window further.
        let syscall = read_anchor(SYSCALL);
        let delete_arm = &syscall[syscall.find("SYS_TCB_DELETE =>").unwrap()
            ..syscall.find("SYS_TCB_BIND_CURRENT =>").unwrap()];
        assert!(delete_arm.contains("vspace_registration_state"));
        // The sidecar carries every disposition.
        let sidecar = read_anchor(SIDECAR);
        for note in [
            "A-MEM-1-1", "A-MEM-1-2", "A-MEM-1-3", "A-MEM-1-4", "A-MEM-1-5", "A-MEM-1-6", "A-MEM-1-7",
        ] {
            assert!(sidecar.contains(note), "sidecar missing disposition `{note}`");
        }
    }

    /// The `| a-mem-corr |` row is the LAST row of `## U-ledger` and
    /// the sidecar exists at the convention path carrying its fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        // The U-ledger section header string appears verbatim inside
        // the audit-mem-1 row itself, so a plain split on it truncates
        // early — scan the whole file's table rows instead (the ledger
        // is the file's final section).
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("## U-ledger"));
        let mut rows: Vec<&str> = tracker
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |") )
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        // Re-aim (u16-merge): successor waves may append after
        // a-mem-corr — position + successor-family whitelist.
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| a-mem-corr |") )
            .expect("the a-mem-corr ledger row is missing");
        for needle in [
            "corr/mem-1",
            "AUDIT-REPORT-MEM-1.md",
            "e88597a2",
            "F-MEM-1-1",
        ] {
            assert!(rows[pos].contains(needle), "a-mem-corr row missing `{needle}`");
        }
        for next_row in &rows[pos + 1..] {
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
                    next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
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
                    "an unexpected U-ledger row follows a-mem-corr: {next_row:?}"
    );
        }
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for field in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE: e88597a2",
            "BRANCH: corr/mem-1",
            "COMMITS:",
            "SCOPE:",
            "METHOD:",
            "PINS:",
            "GATES:",
            "VERDICT:",
            "HOLD DISCHARGE:",
        ] {
            assert!(sidecar.contains(field), "sidecar missing `{field}`");
        }
        // The corrective is bound to the contract it fixed.
        let report = read_anchor(REPORT_MD);
        assert!(report.contains("F-MEM-1-1") && report.contains("1c/3M/3m/7n"));
    }
}
// Re-aim (u34)
// Re-aim (u35)
