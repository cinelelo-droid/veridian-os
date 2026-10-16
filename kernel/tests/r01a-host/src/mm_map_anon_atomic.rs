//! LANE-09 (memory-mm) — SYS_VSPACE_MAP_ANON atomicity regression.
//!
//! The per-page loop (`kernel/src/syscall/mod.rs`,
//! `SYS_VSPACE_MAP_ANON` arm) maps one page at a time. Pre-fix, a
//! mid-loop failure — next VA already mapped, PMM OOM, or a page-table
//! allocation error inside `map_page` — returned `u64::MAX` with every
//! earlier page still mapped and its backing frame still allocated: a
//! half-applied syscall whose frames leak until the VSpace dies (an
//! untracked leak a caller can amplify by retrying against a known-bad
//! tail page).
//!
//! Fix: `helpers::rollback_anon_user_pages` walks the pages mapped so
//! far, unmaps each, and frees its backing frame — unmap BEFORE free,
//! fail-closed: a frame whose unmap fails (`UnmapError::ShootdownFailed`
//! — stale translations may persist) is retained, and `cap_owns_phys` is
//! consulted defensively so a cap-owned frame is never freed, matching
//! the `destroy_vspace` leaf rule. The frames are PMM allocations made
//! inside the call — never retyped, never delegated — so no capability
//! can legitimately own them.
//!
//! Production page-table derefs and the syscall dispatch body are not
//! compiled on host. These tests mirror the loop and the rollback with
//! the real `PageTableManager`/PMM-free-log/`cap_owns_phys` model and
//! pin the production wiring by source so the mirrors cannot drift.
//! Software-model evidence only — no hardware claim.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::cap::untyped::UntypedMemory;
    use crate::mm::address::{PhysAddr, VirtAddr, PAGE_SIZE};
    use crate::mm::pmm::PMM;
    use crate::mm::user_range::USER_CANONICAL_TOP;
    use crate::mm::vmm::{self, PageTableManager};
    use crate::sched::scheduler;

    use crate::test_sync::SHARED_STATE as TEST_LOCK;

    const BASE: u64 = 0x0000_0040_0000;
    const VSPACE: u64 = 0x0310_0000;

    /// Mirrors r19_vspace_b2's fresh_space: BOOT_INFO usable RAM (the
    /// untyped range below lives at 0x20_0000, the model PMM's base) and
    /// a real CDT — `test_insert_cap` allocates CDT edges.
    fn fresh_space() -> Box<CapabilitySpace> {
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        unsafe {
            crate::BOOT_INFO = None;
        }
        let info = Box::new(crate::BootInfo {
            memory_map: crate::MemoryMap::empty(),
            framebuffer: None,
        });
        let info: &'static mut crate::BootInfo = Box::leak(info);
        info.memory_map.add_region(crate::MemoryRegion {
            start: 0x20_0000,
            size: 0x20_0000,
            kind: crate::boot_info::MemoryRegionKind::Usable,
        });
        unsafe {
            crate::BOOT_INFO = Some(info);
        }
        CDT.lock().init(2048);
        scheduler::reset_pending_exits();
        CapabilitySpace::test_force_draining(false);
        CapabilitySpace::test_clear_pending_reclaim();
        CapabilitySpace::test_set_orphan_work_pending(false);
        vmm::reset_vspaces();
        PMM.lock().reset();
        Box::new(EMPTY)
    }

    /// Mirror of the post-fix `SYS_VSPACE_MAP_ANON` per-page loop
    /// (kernel/src/syscall/mod.rs): on ANY mid-loop failure, roll back
    /// every page mapped so far and free its backing frame, then return
    /// the error. `map_fail_at` injects the `vmm.map_page(..).is_err()`
    /// branch — the flat model's `map_page` is infallible, so the
    /// failure is applied at exactly the point production checks
    /// `.is_err()`. OOM is injected through the real `PMM.allocate` via
    /// `TestPmm::set_alloc_budget`. Mutation criterion: drop any
    /// rollback call and the corresponding test below sees a leaked
    /// mapping / missing free.
    fn model_map_anon(
        root: PhysAddr,
        base: u64,
        num_pages: u64,
        space: &mut CapabilitySpace,
        map_fail_at: Option<u64>,
    ) -> Result<(), &'static str> {
        let mut vmm = PageTableManager::new_for_process(root);
        for i in 0..num_pages {
            let v = base + i * PAGE_SIZE;
            if vmm.translate(VirtAddr::new(v)).is_some() {
                model_rollback_anon_user_pages(&mut vmm, base, i, space);
                return Err("vaddr already mapped");
            }
            // `PMM.lock()` must not sit in the match scrutinee: the
            // guard temporary would live to the end of the match, and
            // the None arm's rollback re-locks the PMM — deadlock. This
            // is also why production binds `allocated` first.
            let allocated = PMM.lock().allocate(0);
            let phys = match allocated {
                Some(p) => p,
                None => {
                    model_rollback_anon_user_pages(&mut vmm, base, i, space);
                    return Err("OOM");
                }
            };
            if map_fail_at == Some(i) {
                // Production: `map_page` Err → free the frame we just
                // allocated but couldn't map, then roll back pages 0..i.
                let _ = PMM.lock().free(phys, 0);
                model_rollback_anon_user_pages(&mut vmm, base, i, space);
                return Err("page table OOM");
            }
            vmm.map_page(VirtAddr::new(v), phys);
        }
        Ok(())
    }

    /// Mirror of `helpers::rollback_anon_user_pages`: unmap each page in
    /// `base .. base + mapped*PAGE_SIZE`, then free its backing frame —
    /// unless `cap_owns_phys` reports the frame is cap-owned (the
    /// destroy_vspace leaf rule, fail-closed) or the unmap itself failed
    /// (shootdown unproven — retain, never reuse).
    fn model_rollback_anon_user_pages(
        vmm: &mut PageTableManager,
        base: u64,
        mapped_pages: u64,
        space: &mut CapabilitySpace,
    ) {
        for i in 0..mapped_pages {
            let va = base + i * PAGE_SIZE;
            match vmm.unmap_page(VirtAddr::new(va)) {
                Ok(phys) => {
                    if space.cap_owns_phys(phys) {
                        continue;
                    }
                    let _ = PMM.lock().free(phys, 0);
                }
                Err(_) => {}
            }
        }
    }

    /// Mirror of the L15 range gate in the arm: the whole span must stay
    /// inside the canonical user half — validated before the loop so no
    /// page address arithmetic can wrap or reach the kernel half.
    fn model_validate_anon_range(user_vaddr: u64, size: u64) -> Result<(), &'static str> {
        if size == 0 || size % PAGE_SIZE != 0 {
            return Err("invalid size");
        }
        if user_vaddr == 0 || user_vaddr % PAGE_SIZE != 0 || user_vaddr > USER_CANONICAL_TOP {
            return Err("invalid vaddr");
        }
        match user_vaddr.checked_add(size) {
            Some(end) if end <= USER_CANONICAL_TOP + 1 => Ok(()),
            _ => Err("vaddr+size escapes user range"),
        }
    }

    /// Primary defect: the third page is already mapped. The call fails
    /// and pages 0..3 — mapped by THIS call — must be unmapped with
    /// their frames returned; the pre-existing page-3 mapping is foreign
    /// state and must survive untouched.
    #[test]
    fn already_mapped_mid_loop_rolls_back_earlier_pages() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut space = fresh_space();

        let root = PhysAddr::new(VSPACE);
        let foreign = PhysAddr::new(0x00A0_0000);
        vmm::register_vspace(root, crate::cap::capability::OWNER_ROOT_NONE);
        PageTableManager::new_for_process(root)
            .map_page(VirtAddr::new(BASE + 3 * PAGE_SIZE), foreign);

        let _ = PMM.lock().take_free_log();
        let result = model_map_anon(root, BASE, 6, &mut space, None);
        assert_eq!(result, Err("vaddr already mapped"));

        // Pages 0..3 were rolled back — VA and frame both reclaimed.
        for i in 0..3 {
            assert_eq!(
                PageTableManager::new_for_process(root)
                    .translate(VirtAddr::new(BASE + i * PAGE_SIZE)),
                None,
                "page {i} must be unmapped by rollback"
            );
        }
        let log = PMM.lock().take_free_log();
        assert_eq!(
            log.len(),
            3,
            "exactly the 3 frames this call allocated are freed — {log:?}"
        );
        assert!(log.iter().all(|(_, order, r)| *order == 0 && r.is_ok()));

        // The foreign mapping the loop tripped over is untouched.
        assert_eq!(
            PageTableManager::new_for_process(root)
                .translate(VirtAddr::new(BASE + 3 * PAGE_SIZE)),
            Some(foreign),
            "rollback must not unmap pages it did not map"
        );
    }

    /// PMM exhaustion at page 4 of 8: the four earlier mappings and all
    /// four frames are rolled back — nothing mapped, everything freed.
    #[test]
    fn oom_mid_loop_rolls_back_all_mapped_pages() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut space = fresh_space();

        let root = PhysAddr::new(VSPACE);
        vmm::register_vspace(root, crate::cap::capability::OWNER_ROOT_NONE);
        PMM.lock().set_alloc_budget(4);

        let _ = PMM.lock().take_free_log();
        let result = model_map_anon(root, BASE, 8, &mut space, None);
        assert_eq!(result, Err("OOM"));

        for i in 0..8 {
            assert_eq!(
                PageTableManager::new_for_process(root)
                    .translate(VirtAddr::new(BASE + i * PAGE_SIZE)),
                None,
                "page {i} must not survive a failed call"
            );
        }
        let log = PMM.lock().take_free_log();
        assert_eq!(
            log.len(),
            4,
            "all 4 allocated frames return to the PMM — {log:?}"
        );
        assert!(log.iter().all(|(_, order, r)| *order == 0 && r.is_ok()));
    }

    /// `map_page` failure at page 5 of 7: the frame that could not be
    /// mapped is freed directly, pages 0..5 are rolled back — every
    /// frame the call touched is freed exactly once.
    #[test]
    fn map_failure_rolls_back_prior_pages_and_frees_failed_frame() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut space = fresh_space();

        let root = PhysAddr::new(VSPACE);
        vmm::register_vspace(root, crate::cap::capability::OWNER_ROOT_NONE);

        let _ = PMM.lock().take_free_log();
        let result = model_map_anon(root, BASE, 7, &mut space, Some(5));
        assert_eq!(result, Err("page table OOM"));

        for i in 0..7 {
            assert_eq!(
                PageTableManager::new_for_process(root)
                    .translate(VirtAddr::new(BASE + i * PAGE_SIZE)),
                None,
                "page {i} must not survive a failed call"
            );
        }
        let log = PMM.lock().take_free_log();
        // 5 rolled-back frames + 1 frame that failed to map.
        assert_eq!(
            log.len(),
            6,
            "5 rolled-back + 1 unmapped frame freed — {log:?}"
        );
        let mut addrs: Vec<u64> = log.iter().map(|(a, _, _)| a.as_u64()).collect();
        addrs.sort_unstable();
        addrs.dedup();
        assert_eq!(
            addrs.len(),
            6,
            "each frame freed exactly once — no double-free — {log:?}"
        );
    }

    /// Success path: every page stays mapped, no frame is freed — the
    /// frames now belong to the VSpace (destroy_vspace reclaims them).
    #[test]
    fn successful_map_preserves_all_mappings_and_frames() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut space = fresh_space();

        let root = PhysAddr::new(VSPACE);
        vmm::register_vspace(root, crate::cap::capability::OWNER_ROOT_NONE);

        let _ = PMM.lock().take_free_log();
        model_map_anon(root, BASE, 6, &mut space, None).expect("map anon");

        let first_frame = PhysAddr::new(0x20_0000);
        for i in 0..6 {
            assert_eq!(
                PageTableManager::new_for_process(root)
                    .translate(VirtAddr::new(BASE + i * PAGE_SIZE)),
                Some(PhysAddr::new(first_frame.as_u64() + i * PAGE_SIZE)),
                "page {i} keeps its mapping"
            );
        }
        assert!(
            PMM.lock().take_free_log().is_empty(),
            "a successful call frees nothing"
        );
    }

    /// Ownership defense: if `cap_owns_phys` reports a rolled-back frame
    /// as cap-owned (e.g. an untyped range overlaps it — impossible for
    /// a fresh PMM allocation, but the guard must hold), rollback
    /// retains it rather than freeing a foreign frame — the
    /// destroy_vspace leaf convention.
    #[test]
    fn cap_owned_frame_is_retained_never_freed_by_rollback() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut space = fresh_space();

        // An untyped covering the frames the model PMM is about to hand
        // out makes `cap_owns_phys` true for them — exercising the
        // fail-closed guard without weakening it.
        let ut = UntypedMemory::new_owned(PhysAddr::new(0x20_0000), 16, 0);
        let ut_handle = space.alloc_untyped(ut).expect("alloc untyped");
        let root_cnode = space.test_create_cnode(6).expect("root CNode");
        space
            .test_insert_cap(
                root_cnode,
                0,
                Capability::for_object(CapType::Untyped, CapRights::ALL, ut_handle),
            )
            .expect("untyped cap");
        assert!(
            space.cap_owns_phys(PhysAddr::new(0x20_0000)),
            "the untyped range must claim the model PMM's frames"
        );

        let root = PhysAddr::new(VSPACE);
        vmm::register_vspace(root, crate::cap::capability::OWNER_ROOT_NONE);
        // Pre-seed page 2 so the call fails after mapping pages 0,1.
        PageTableManager::new_for_process(root)
            .map_page(VirtAddr::new(BASE + 2 * PAGE_SIZE), PhysAddr::new(0x00B0_0000));

        let _ = PMM.lock().take_free_log();
        let result = model_map_anon(root, BASE, 4, &mut space, None);
        assert_eq!(result, Err("vaddr already mapped"));

        // Pages unmapped (VA released) but the cap-owned frames are
        // retained — never freed out from under their owner.
        for i in 0..2 {
            assert_eq!(
                PageTableManager::new_for_process(root)
                    .translate(VirtAddr::new(BASE + i * PAGE_SIZE)),
                None,
                "page {i} still unmapped"
            );
        }
        assert!(
            PMM.lock().take_free_log().is_empty(),
            "cap-owned frames must not be freed by rollback"
        );
    }

    /// L15 range bound: the gate rejects spans that overflow the
    /// canonical user half or wrap u64 — before a single allocation or
    /// page-table edit. Rollback can therefore never address a page
    /// outside the validated range.
    #[test]
    fn range_bound_rejects_out_of_range_and_overflow_before_allocating() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _space = fresh_space();

        // Last valid page + one more page would end at TOP+2 — reject.
        let last_page = USER_CANONICAL_TOP - (PAGE_SIZE - 1);
        assert_eq!(
            model_validate_anon_range(last_page, 2 * PAGE_SIZE),
            Err("vaddr+size escapes user range"),
            "span crossing the canonical top must reject"
        );
        // Exactly to the top is fine.
        assert_eq!(model_validate_anon_range(last_page, PAGE_SIZE), Ok(()));
        // checked_add overflow must reject, not wrap.
        assert_eq!(
            model_validate_anon_range(0x1000, u64::MAX - (PAGE_SIZE - 1)),
            Err("vaddr+size escapes user range"),
            "u64 overflow of vaddr+size must reject"
        );
        // Classic rejections unchanged.
        assert_eq!(model_validate_anon_range(0, PAGE_SIZE), Err("invalid vaddr"));
        assert_eq!(
            model_validate_anon_range(0x1234, PAGE_SIZE),
            Err("invalid vaddr")
        );
        assert_eq!(model_validate_anon_range(0x1000, 0), Err("invalid size"));
        assert_eq!(
            model_validate_anon_range(0x1000, PAGE_SIZE + 1),
            Err("invalid size")
        );

        // Rejected ranges performed no allocation and no mapping.
        assert!(PMM.lock().take_free_log().is_empty());
    }

    /// Source gate for the production fix — asserts the rollback wiring
    /// inside the real bodies so the mirrors cannot drift:
    ///
    /// * The MAP_ANON arm still carries L15's `checked_add(size)` bound
    ///   against `USER_CANONICAL_TOP + 1`, BEFORE the per-page loop.
    /// * Every `return u64::MAX` inside the per-page loop is preceded by
    ///   a `rollback_anon_user_pages` call — no failure path escapes
    ///   with mappings installed.
    /// * `helpers::rollback_anon_user_pages` unmaps each page BEFORE any
    ///   free, frees only through `PMM.lock().free`, and consults
    ///   `cap_owns_phys` so a cap-owned frame is retained.
    ///
    /// Mutation criterion: remove any rollback call, reorder unmap after
    /// free, or drop the L15 bound and these assertions fail even though
    /// the model tests still pass.
    #[test]
    fn map_anon_atomicity_pinned_by_source() {
        // Working copies may carry CRLF endings (core.eol=lf stores LF);
        // normalize so line-anchored patterns match either way.
        let mod_src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/syscall/mod.rs"
        ))
        .expect("read syscall/mod.rs")
        .replace("\r\n", "\n");

        let arm_start = mod_src
            .find("SYS_VSPACE_MAP_ANON =>")
            .expect("SYS_VSPACE_MAP_ANON arm");
        let arm_end = mod_src[arm_start..]
            .find("SYS_VIRTIO_SETUP_QUEUE =>")
            .map(|i| arm_start + i)
            .expect("next syscall arm");
        let arm = &mod_src[arm_start..arm_end];

        // L15 bound preserved: checked_add + canonical-top test precede
        // the per-page loop.
        let bound = arm.find("checked_add(size)").expect("L15 checked_add bound");
        let top = arm
            .find("USER_CANONICAL_TOP + 1")
            .expect("L15 canonical-top end check");
        let loop_start = arm.find("for i in 0..num_pages").expect("per-page loop");
        assert!(
            bound < loop_start && top < loop_start,
            "the range bound must validate BEFORE any page is mapped"
        );

        // Every failure return inside the loop rolls back first.
        let loop_body = &arm[loop_start..];
        let loop_end = loop_body.find("\n            }\n").unwrap_or(loop_body.len());
        let loop_body = &loop_body[..loop_end.min(loop_body.len())];
        let rollbacks = loop_body.matches("rollback_anon_user_pages").count();
        let failures = loop_body.matches("return u64::MAX").count();
        assert_eq!(
            rollbacks, failures,
            "each failure exit inside the loop must roll back ({rollbacks} \
             rollbacks vs {failures} failure returns)"
        );
        assert!(
            failures >= 3,
            "expected the already-mapped, OOM, and map-failure exits"
        );
        // Order inside the loop: each rollback precedes its return.
        let mut cursor = 0usize;
        while let Some(rel) = loop_body[cursor..].find("return u64::MAX") {
            let ret = cursor + rel;
            let rb = loop_body[cursor..ret].rfind("rollback_anon_user_pages");
            assert!(
                rb.is_some(),
                "a failure return at offset {ret} has no rollback before it"
            );
            cursor = ret + 1;
        }

        // Deadlock discipline: PMM.lock() must not sit in a match
        // scrutinee whose arm rolls back — the scrutinee guard would be
        // held while the arm re-locks the PMM. Production binds the
        // allocation result first (`let allocated = ...`).
        assert!(
            !loop_body.contains("match crate::mm::pmm::PMM.lock()"),
            "PMM.lock() in a match scrutinee reaches an arm that re-locks"
        );

        // helpers.rs: the rollback unmaps before freeing and honours the
        // cap-ownership leaf rule.
        let helpers_src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/syscall/helpers.rs"
        ))
        .expect("read syscall/helpers.rs")
        .replace("\r\n", "\n");
        let rb = helpers_src
            .find("fn rollback_anon_user_pages")
            .expect("rollback_anon_user_pages exists");
        let rb_end = helpers_src[rb..]
            .find("\n}\n")
            .map(|i| rb + i)
            .expect("rollback fn body");
        let rb_body = &helpers_src[rb..rb_end];
        let unmap = rb_body.find("unmap_page").expect("rollback unmaps");
        let free = rb_body
            .find("PMM.lock().free(phys, 0)")
            .expect("rollback frees the backing frame");
        assert!(
            unmap < free,
            "rollback must unmap the page BEFORE freeing its frame"
        );
        assert!(
            rb_body.contains("cap_owns_phys"),
            "rollback must consult cap_owns_phys — the destroy_vspace leaf rule"
        );
        // The cap-owned check must gate the free.
        let owns = rb_body.find("cap_owns_phys").unwrap();
        assert!(
            owns < free,
            "cap_owns_phys must be consulted before the frame is freed"
        );
    }
}
