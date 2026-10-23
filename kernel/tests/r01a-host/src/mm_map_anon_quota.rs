//! LANE-09 r7 (memory-mm) — SYS_VSPACE_MAP_ANON quota seam.
//!
//! The dev-gated arm now enforces the per-row mapped-page budget AT
//! THE MAP SITE: before the first PMM allocation it counts the
//! caller VSpace's present user-half leaf PTEs
//! (`mm/vmm.rs::count_user_leaf_pages`) and refuses
//! `num_pages > MAP_ANON_VSPACE_BUDGET - mapped` — the kernel mirror
//! of init's `frameut::ROW_QUOTA_PAGES` = 256 pages. Because the
//! figure is DERIVED from the live tables, spawn-installed pages,
//! cap-mapped frames, provisioned stacks, and earlier anon growth
//! all count — no shadow ledger can drift from the PTE truth.
//!
//! The same commit also scrubs each allocated frame through the
//! direct map before `map_page` installs it — the spawn path zeroes
//! through init's scratch window; the anon path had no such window,
//! so a recycled PMM frame used to leak its previous owner's
//! contents into the mapping VSpace.
//!
//! Production page-table derefs and the dispatch body are not
//! compiled on host; the feature itself stays OFF. These tests
//! mirror the arm's sequence (count → gate → map-loop → rollback)
//! and pin the production wiring by source. Software-model evidence
//! only — no hardware claim.

#[cfg(test)]
mod tests {
    use crate::cap::capability::Capability;
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::cap::untyped::UntypedMemory;
    use crate::mm::address::{PhysAddr, VirtAddr, PAGE_SIZE};
    use crate::mm::pmm::PMM;
    use crate::mm::vmm::{self, PageTableManager, TRANSLATIONS};
    use crate::sched::scheduler;

    use crate::test_sync::SHARED_STATE as TEST_LOCK;

    const BASE: u64 = 0x0000_0060_0000;
    const VSPACE: u64 = 0x0320_0000;

    /// Mirror twin of `MAP_ANON_VSPACE_BUDGET` (kernel/src/syscall/abi.rs)
    /// — pinned equal to init's `frameut::ROW_QUOTA_PAGES` below.
    const MAP_ANON_VSPACE_BUDGET: u64 = 256;

    /// Same fresh_space shape as mm_map_anon_atomic: BOOT_INFO usable
    /// RAM + a real CDT + cleared PMM/registry/scheduler state.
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
        TRANSLATIONS.lock().clear();
        PMM.lock().reset();
        Box::new(EMPTY)
    }

    /// Mirror of `vmm::count_user_leaf_pages`: the count is DERIVED
    /// from the live table state (model TRANSLATIONS), never a
    /// shadowed counter — spawn maps, cap maps, and earlier anon
    /// growth are indistinguishable by construction.
    fn model_count_user_leaf_pages(root: PhysAddr) -> u64 {
        TRANSLATIONS
            .lock()
            .keys()
            .filter(|(r, _)| *r == root.as_u64())
            .count() as u64
    }

    /// Mirror of the r7 MAP_ANON arm: derived-count quota gate BEFORE
    /// the first allocation, then the same per-page loop + rollback
    /// the atomicity tests pin (`map_fail_at` injects the
    /// `vmm.map_page(..).is_err()` branch — the flat model's map_page
    /// is infallible).
    fn model_map_anon(
        root: PhysAddr,
        base: u64,
        num_pages: u64,
        space: &mut CapabilitySpace,
        map_fail_at: Option<u64>,
    ) -> Result<(), &'static str> {
        let mapped_now = model_count_user_leaf_pages(root);
        if num_pages > MAP_ANON_VSPACE_BUDGET.saturating_sub(mapped_now) {
            return Err("quota");
        }
        let mut vmm = PageTableManager::new_for_process(root);
        for i in 0..num_pages {
            let v = base + i * PAGE_SIZE;
            if vmm.translate(VirtAddr::new(v)).is_some() {
                model_rollback_anon_user_pages(&mut vmm, base, i, space);
                return Err("vaddr already mapped");
            }
            let allocated = PMM.lock().allocate(0);
            let phys = match allocated {
                Some(p) => p,
                None => {
                    model_rollback_anon_user_pages(&mut vmm, base, i, space);
                    return Err("OOM");
                }
            };
            if map_fail_at == Some(i) {
                let _ = PMM.lock().free(phys, 0);
                model_rollback_anon_user_pages(&mut vmm, base, i, space);
                return Err("page table OOM");
            }
            vmm.map_page(VirtAddr::new(v), phys);
        }
        Ok(())
    }

    /// Same rollback mirror as mm_map_anon_atomic: unmap each page in
    /// `base .. base + mapped*PAGE_SIZE`, free its frame unless
    /// cap-owned (the destroy_vspace leaf rule, fail-closed).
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

    /// Primary defect the seam closes: a vspace already holding 70
    /// mapped pages (a spawned child's footprint) may not grow 200
    /// more — the gate refuses BEFORE any allocation, mapping, or
    /// mutation, so nothing leaks and the ledger stays exact.
    #[test]
    fn quota_refuses_before_allocating_when_over_budget() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut space = fresh_space();

        let root = PhysAddr::new(VSPACE);
        vmm::register_vspace(root, crate::cap::capability::OWNER_ROOT_NONE);
        // Spawn-installed footprint: 70 leaves (image + stack + heap).
        for i in 0..70u64 {
            PageTableManager::new_for_process(root)
                .map_page(VirtAddr::new(BASE + i * PAGE_SIZE), PhysAddr::new(0x40_0000 + i * PAGE_SIZE));
        }
        assert_eq!(model_count_user_leaf_pages(root), 70);

        let _ = PMM.lock().take_free_log();
        let result = model_map_anon(root, BASE + 70 * PAGE_SIZE, 200, &mut space, None);
        assert_eq!(result, Err("quota"));

        // Nothing allocated, nothing mapped: the refusal is pre-loop.
        assert!(
            PMM.lock().take_free_log().is_empty(),
            "a refused call must not free what it never allocated"
        );
        assert_eq!(
            model_count_user_leaf_pages(root),
            70,
            "the leaf count must be unchanged by a refused call"
        );
    }

    /// Edge semantics match `quota_allows` (`<=` admits): a vspace at
    /// 70 may take exactly 186 more to land ON the 256-page cap; the
    /// very next page refuses.
    #[test]
    fn quota_admits_to_cap_then_refuses_next_page() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut space = fresh_space();

        let root = PhysAddr::new(VSPACE);
        vmm::register_vspace(root, crate::cap::capability::OWNER_ROOT_NONE);
        for i in 0..70u64 {
            PageTableManager::new_for_process(root)
                .map_page(VirtAddr::new(BASE + i * PAGE_SIZE), PhysAddr::new(0x40_0000 + i * PAGE_SIZE));
        }

        let grow_base = BASE + 70 * PAGE_SIZE;
        model_map_anon(root, grow_base, MAP_ANON_VSPACE_BUDGET - 70, &mut space, None)
            .expect("cap-bound request must succeed");
        assert_eq!(
            model_count_user_leaf_pages(root),
            MAP_ANON_VSPACE_BUDGET,
            "the vspace lands exactly on the cap"
        );

        // One more page: over the cap — refused, count unchanged.
        assert_eq!(
            model_map_anon(root, grow_base + (MAP_ANON_VSPACE_BUDGET - 70) * PAGE_SIZE, 1, &mut space, None),
            Err("quota")
        );
        assert_eq!(model_count_user_leaf_pages(root), MAP_ANON_VSPACE_BUDGET);
    }

    /// The derived count charges EVERYTHING the vspace holds — anon
    /// growth accumulates across calls the same way spawn-installed
    /// pages do. Two sequential grants of 90 pages each on a 70-page
    /// footprint admit the first (160) and refuse the second (250 →
    /// 260 > 256 is wrong — 70+90+90=250 ≤ 256, admits; a THIRD 90
    /// would hit 340 > 256, refuses).
    #[test]
    fn earlier_anon_growth_counts_toward_budget() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut space = fresh_space();

        let root = PhysAddr::new(VSPACE);
        vmm::register_vspace(root, crate::cap::capability::OWNER_ROOT_NONE);
        for i in 0..70u64 {
            PageTableManager::new_for_process(root)
                .map_page(VirtAddr::new(BASE + i * PAGE_SIZE), PhysAddr::new(0x40_0000 + i * PAGE_SIZE));
        }
        let grow = BASE + 70 * PAGE_SIZE;
        model_map_anon(root, grow, 90, &mut space, None).expect("first grant");
        model_map_anon(root, grow + 90 * PAGE_SIZE, 90, &mut space, None)
            .expect("second grant: 70+90+90=250 <= 256");
        assert_eq!(
            model_map_anon(root, grow + 180 * PAGE_SIZE, 7, &mut space, None),
            Err("quota"),
            "250+7 > 256 must refuse"
        );
        // Exactly 6 more fits the cap.
        model_map_anon(root, grow + 180 * PAGE_SIZE, 6, &mut space, None)
            .expect("250+6 = 256 admits");
        assert_eq!(model_count_user_leaf_pages(root), 256);
    }

    /// A mid-loop rollback after the gate: the derived count reflects
    /// only what SURVIVES — rollback unmaps the prefix so the count
    /// returns to the pre-call value exactly (a shadow counter would
    /// have to remember to decrement; the table is the truth).
    #[test]
    fn rollback_restores_the_derived_count() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut space = fresh_space();

        let root = PhysAddr::new(VSPACE);
        vmm::register_vspace(root, crate::cap::capability::OWNER_ROOT_NONE);
        assert_eq!(model_count_user_leaf_pages(root), 0);
        // map_page fails at i=4 of 8: 4 frames freed, 4 leaves rolled
        // back — count returns to 0.
        assert_eq!(
            model_map_anon(root, BASE, 8, &mut space, Some(4)),
            Err("page table OOM")
        );
        assert_eq!(
            model_count_user_leaf_pages(root),
            0,
            "rolled-back pages must not count — the tables are the ledger"
        );
        // A retried call sees the honest headroom, not a stale charge.
        model_map_anon(root, BASE, 8, &mut space, None).expect("retry after rollback");
        assert_eq!(model_count_user_leaf_pages(root), 8);
    }

    /// Quota vs foreign pre-seed: a leaf the caller did NOT anon-map
    /// still counts — a remote mapper (init at spawn, or a
    /// REVOKE-shared Frame cap) charging the same vspace consumes the
    /// same budget. That is the honest semantics of "mapped pages".
    #[test]
    fn cap_mapped_foreign_leaves_count_too() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut space = fresh_space();

        let root = PhysAddr::new(VSPACE);
        vmm::register_vspace(root, crate::cap::capability::OWNER_ROOT_NONE);
        // 200 cap-installed leaves (stand-in for any non-anon map).
        for i in 0..200u64 {
            PageTableManager::new_for_process(root)
                .map_page(VirtAddr::new(BASE + i * PAGE_SIZE), PhysAddr::new(0x40_0000 + i * PAGE_SIZE));
        }
        // Only 56 pages of headroom remain.
        model_map_anon(root, BASE + 200 * PAGE_SIZE, 56, &mut space, None)
            .expect("56 <= headroom");
        assert_eq!(
            model_map_anon(root, BASE + 256 * PAGE_SIZE, 1, &mut space, None),
            Err("quota")
        );
    }

    /// Source gate for the production seam — pins the wiring the
    /// mirrors model, so the gate cannot silently drift or be dropped
    /// when the feature is enabled:
    ///
    /// * `count_user_leaf_pages` runs on the caller's root and the
    ///   `MAP_ANON_VSPACE_BUDGET` check precedes the per-page loop AND
    ///   the first `PMM.lock().allocate` — nothing is allocated or
    ///   mapped on a quota refusal.
    /// * The refusal carries the `[MM] map-anon quota refused` marker
    ///   (the typed edge `memhog2`/operators read off the serial log).
    /// * Each allocated frame is scrubbed via `write_bytes` through
    ///   `DIRECT_MAP_OFFSET` before `map_page` — the info-leak fix.
    /// * `MAP_ANON_VSPACE_BUDGET = 256` in abi.rs stays equal to
    ///   init's `frameut::ROW_QUOTA_PAGES` (POOL_BYTES/4096 over
    ///   DYN_SPAWN_MAX).
    ///
    /// Mutation criterion: delete the gate, move it after the first
    /// allocation, drop the zeroing, or decouple the constants and
    /// these assertions fail even though the model tests still pass.
    #[test]
    fn map_anon_quota_gate_pinned_by_source() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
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

        // The gate exists and precedes both the vmm construction and
        // the per-page loop; the first PMM allocate is inside the loop.
        let count = arm
            .find("count_user_leaf_pages(caller_root)")
            .expect("derived leaf count on the caller's root");
        let budget = arm
            .find("MAP_ANON_VSPACE_BUDGET")
            .expect("budget check");
        let marker = arm
            .find("[MM] map-anon quota refused")
            .expect("typed quota marker");
        let vmm_build = arm
            .find("PageTableManager::new_for_process(caller_root)")
            .expect("vmm construction");
        let loop_start = arm.find("for i in 0..num_pages").expect("per-page loop");
        let alloc = arm.find("PMM.lock().allocate(0)").expect("first alloc");
        assert!(
            count < vmm_build && count < loop_start && count < alloc,
            "the leaf count must run before any mapping or allocation"
        );
        assert!(
            budget < vmm_build && budget < loop_start && budget < alloc,
            "the budget check must precede the loop"
        );
        assert!(
            marker > budget && marker < loop_start,
            "the [MM] marker belongs to the quota refusal, inside the gate"
        );

        // Zeroing: every allocated frame is scrubbed through the
        // direct map before map_page installs it.
        let alloc_pos = alloc;
        let zero = arm.find("write_bytes").expect("frame scrub");
        let map = arm.find("vmm.map_page(").expect("map_page call");
        assert!(
            alloc_pos < zero && zero < map,
            "the frame must be zeroed between allocate and map"
        );
        assert!(
            arm.contains("DIRECT_MAP_OFFSET"),
            "the scrub goes through the direct map"
        );

        // The budget constant is the kernel mirror of the init-side
        // per-row cap — same number, same formula provenance.
        let abi = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/syscall/abi.rs"
        ))
        .expect("read abi.rs")
        .replace("\r\n", "\n");
        assert!(
            abi.contains("MAP_ANON_VSPACE_BUDGET: u64 = 256"),
            "kernel budget must be the literal 256-page mirror"
        );
        let frameut = std::fs::read_to_string(format!(
            "{}/../../../init/src/frameut.rs",
            env!("CARGO_MANIFEST_DIR")
        ))
        .expect("read frameut.rs")
        .replace("\r\n", "\n");
        assert!(
            frameut.contains("POOL_BYTES / 4096) / crate::dynrows::DYN_SPAWN_MAX"),
            "init's ROW_QUOTA_PAGES keeps the fair-share formula"
        );
        // The arithmetic equality: (4 MiB / 4 KiB) / 4 rows = 256.
        assert_eq!((1u64 << 22) / 4096 / 4, MAP_ANON_VSPACE_BUDGET);

        // The production walker exists in mm/vmm.rs, feature-gated
        // with the arm that calls it.
        let vmm_src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/mm/vmm.rs"
        ))
        .expect("read mm/vmm.rs")
        .replace("\r\n", "\n");
        let gate = vmm_src
            .find("pub fn count_user_leaf_pages")
            .expect("walker exists");
        let cfg = vmm_src[..gate]
            .rfind("#[cfg(feature = \"vspace-map-anon\")]")
            .expect("walker is feature-gated");
        assert!(gate - cfg < 400, "cfg attribute must sit on the walker");
        // The walker is a read-only leaf count — no frees inside, and it
        // must descend ALL FOUR levels: the first QEMU evidence run
        // caught a three-level walk counting populated PD entries (PT
        // pointers) as leaves — mapped_now froze at 5 while hundreds of
        // real pages mapped. Pin the four loop levels.
        let body = &vmm_src[gate..gate + 4500.min(vmm_src.len() - gate)];
        for level_var in ["pml4_i", "pdpt_i", "pd_i", "pt_i"] {
            assert!(
                body.contains(level_var),
                "the leaf walk must descend {level_var} (4-level tables)"
            );
        }
        assert!(
            body.contains("pt.entries[pt_i]"),
            "the counted unit must be the PT leaf, not a table pointer"
        );
        assert!(
            !body.contains("pmm.lock().free"),
            "the leaf walk must not free"
        );
    }

    /// Untyped-overlap defense still applies to the scrub: the
    /// allocated frame is a raw PMM page — by provenance disjoint
    /// from every live untyped range — so the scrub writes memory
    /// this syscall alone owns. (Pinned by the arm's allocate→scrub→
    /// map order above; kept here as the explicit security note.)
    #[test]
    fn scrub_only_touches_pmm_owned_frames() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut space = fresh_space();

        // An untyped claiming the model PMM's range does NOT make the
        // allocation cap-owned — provenance says PMM.allocate output
        // is disjoint (the rollback defense consults cap_owns_phys
        // only when freeing, never to skip the scrub).
        let ut = UntypedMemory::new_owned(PhysAddr::new(0x20_0000), 16, 0);
        let ut_handle = space.alloc_untyped(ut).expect("alloc untyped");
        let root_cnode = space.test_create_cnode(6).expect("root CNode");
        space
            .test_insert_cap(
                root_cnode,
                0,
                Capability::for_object(
                    crate::cap::capability::CapType::Untyped,
                    crate::cap::capability::CapRights::ALL,
                    ut_handle,
                ),
            )
            .expect("untyped cap");

        let root = PhysAddr::new(VSPACE);
        vmm::register_vspace(root, crate::cap::capability::OWNER_ROOT_NONE);
        model_map_anon(root, BASE, 4, &mut space, None).expect("map still works");
        assert_eq!(model_count_user_leaf_pages(root), 4);
    }
}
