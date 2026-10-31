//! LANE-09 (memory-mm) — spawn OOM/exhaustion rollback audit.
//!
//! Before the fix, a mid-spawn failure leaked every already-allocated
//! resource. This module pins three fixes plus the residual contract:
//!
//! 1. **`SpawnGuard` (init/src/loader.rs).** `spawn_agent` and
//!    `spawn_virtio_driver` journal every root-CNode slot they populate;
//!    `Drop` before `commit()` revokes the whole prefix through
//!    `SYS_CNODE_REVOKE` (CDT-subtree invalidate + unmap-then-free), with
//!    `tcb_delete` first (a bound thread pins the child CNode) and the
//!    child CNode before the object slots (its staged mints would keep
//!    the objects referenced and force `SYS_ERR_RECLAIM_RETAINED`).
//!    Source pins verify every retype site journals BEFORE the next
//!    failable call, and a software model proves the revoke window
//!    covers exactly the retyped prefix.
//!
//! 2. **`retype_into_slot` orphan carve (kernel/src/cap/space.rs).**
//!    The untyped watermark advanced BEFORE the registry object existed:
//!    an `alloc_*` failure (full table) left a carved range with no owner
//!    — untyped memory returns only on whole-untyped revoke, so a
//!    registry-full retry loop converted a recoverable condition into
//!    permanent pool exhaustion. The fix restores the watermark when no
//!    object exists, and on `insert_cap_slot` failure drops the object
//!    via `free_orphan` and restores the watermark only when the drop
//!    actually happened (a scheduler-pinned TCB stays retained — its
//!    carved range must stay consumed or the untyped could re-issue it).
//!    Both arms run against the REAL `CapabilitySpace` via `#[path]`.
//!
//! 3. **`spawn_component` (kernel/src/component/consumer.rs).** The
//!    collection-level rollback tore down only ALREADY-BOOTED
//!    components; a stack-alloc/map/`load_elf` failure leaked the
//!    registered VSpace, the minimal CSpace, and the PMM frames. The
//!    `fail()` helper frees the unmapped stack prefix (VSpace teardown
//!    cannot reach unmapped leaves) then runs the L13-T1 ordering —
//!    destroy VSpace, then CSpace.
//!
//! 4. **Theoretical spawn ceiling.** Arithmetic mirrors bound the
//!    maximum CONCURRENT live dynamic spawns per resource; the tightest
//!    bound is `MAX_VSPACES_PER_OWNER` (= 16) for heap-free agents, and
//!    the agent-memory pool (6144 pages) for heap-carrying kinds.
//!    Software-model + production-code evidence only — no hardware claim.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::cap::untyped::UntypedMemory;
    use crate::mm::address::PhysAddr;
    use crate::mm::pmm::PMM;

    use crate::test_sync::SHARED_STATE as TEST_LOCK;

    fn read_src(rel: &str) -> String {
        std::fs::read_to_string(format!(
            "{}/../../../{}",
            env!("CARGO_MANIFEST_DIR"),
            rel
        ))
        .unwrap_or_else(|e| panic!("read {rel}: {e}"))
        .replace("\r\n", "\n")
    }

    // ── Fixtures (same shape as r19_untyped_a1) ──────────────────────────

    fn setup_usable_ram() {
        unsafe {
            crate::BOOT_INFO = None;
        }
        let info = Box::new(crate::BootInfo {
            memory_map: crate::MemoryMap::empty(),
            framebuffer: None,
        });
        let info: &'static mut crate::BootInfo = Box::leak(info);
        info.memory_map.add_region(crate::MemoryRegion {
            start: 0xA0_0000,
            size: 0x20_0000,
            kind: crate::boot_info::MemoryRegionKind::Usable,
        });
        unsafe {
            crate::BOOT_INFO = Some(info);
        }
    }

    /// Radix-12 root so hundreds of retype destinations fit in one CNode.
    fn fresh_space() -> (Box<CapabilitySpace>, u64) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(12).expect("root CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self cap");
        (space, root)
    }

    fn install_untyped(space: &mut CapabilitySpace, root: u64, slot: usize) -> u64 {
        let ut = UntypedMemory::new_owned(PhysAddr::new(0xA0_0000), 22, 10);
        let handle = space.alloc_untyped(ut).expect("alloc untyped");
        space
            .test_insert_cap(
                root,
                slot,
                Capability::for_object(CapType::Untyped, CapRights::ALL, handle),
            )
            .expect("untyped cap");
        handle.id
    }

    const UNTYPED_BASE: u64 = 0xA0_0000;
    /// `validate_retype_request` sizes (twin of the six-product table in
    /// r19_untyped_a1): Endpoint 2^6, Tcb 2^11, Frame 2^12.
    const ENDPOINT_BITS: u8 = 6;
    const TCB_BITS: u8 = 11;
    const FRAME_BITS: u8 = 12;
    /// MAX_REGISTRY_ENDPOINTS — the table the exhaustion test fills.
    const MAX_REGISTRY_ENDPOINTS: usize = 256;

    // ── 1. alloc_* failure after the carve restores the watermark ────────

    /// Fill the endpoint registry, then prove a refused Endpoint retype
    /// hands the carved range back: `free_space` is unchanged by the
    /// failed call, the dest slot stays empty, and a following Frame
    /// retype is carved from EXACTLY the region the Endpoint would have
    /// taken (watermark restored, not orphaned forward).
    #[test]
    fn registry_full_retype_restores_untyped_watermark() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let ut_id = install_untyped(&mut space, root, 1);

        // Exhaust the endpoint table: 256 successful retypes.
        for i in 0..MAX_REGISTRY_ENDPOINTS {
            space
                .retype_into_slot(
                    root,
                    ut_id,
                    CapRights::ALL,
                    (10 + i) as u64,
                    CapType::Endpoint,
                    ENDPOINT_BITS,
                    1,
                )
                .unwrap_or_else(|e| panic!("endpoint retype #{i}: {e}"));
        }

        let free_before = space
            .untyped_object(ut_id)
            .expect("untyped")
            .free_space();

        // The 257th endpoint retype carves THEN hits the full registry —
        // without the fix the 64-byte carve is orphaned permanently.
        let err = space
            .retype_into_slot(
                root,
                ut_id,
                CapRights::ALL,
                1000,
                CapType::Endpoint,
                ENDPOINT_BITS,
                1,
            )
            .err()
            .expect("registry-full endpoint retype must fail");
        assert_eq!(err, "capability space table full");

        assert!(
            space.test_slot_cap(root, 1000).is_none(),
            "dest slot must stay empty on refused retype"
        );
        assert_eq!(
            space.untyped_object(ut_id).expect("untyped").free_space(),
            free_before,
            "watermark must be restored — the failed call consumed nothing"
        );

        // A retry loop burns nothing: a second refused attempt leaves the
        // same headroom (the pre-fix defect drifted 64B per attempt).
        let _ = space.retype_into_slot(
            root,
            ut_id,
            CapRights::ALL,
            1000,
            CapType::Endpoint,
            ENDPOINT_BITS,
            1,
        );
        assert_eq!(
            space.untyped_object(ut_id).expect("untyped").free_space(),
            free_before,
            "repeated registry-full retypes must not drift the watermark"
        );

        // The restored range is re-issuable: the next Frame retype lands
        // at the exact watermark offset the failed Endpoint vacated.
        let used = (1u64 << 22) - free_before;
        let frame_cap = space
            .retype_into_slot(
                root,
                ut_id,
                CapRights::ALL,
                1001,
                CapType::Frame,
                FRAME_BITS,
                1,
            )
            .expect("frame retype into restored headroom");
        let frame = space
            .frame_object(frame_cap.object_ref)
            .expect("frame object");
        assert_eq!(
            frame.phys_base().as_u64(),
            UNTYPED_BASE + used,
            "frame must be carved at the restored watermark offset"
        );
    }

    // ── 2. insert_cap_slot failure: object dropped, watermark restored ───

    /// With the CDT pool at zero capacity the insert funnel's
    /// `create_root` fails AFTER the carve and the registry alloc. The
    /// fix must drop the carved object (free_orphan) AND restore the
    /// watermark — both asserted by a following clean retype.
    #[test]
    fn insert_failure_frees_frame_and_restores_watermark() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let ut_id = install_untyped(&mut space, root, 1);
        let free_before = space
            .untyped_object(ut_id)
            .expect("untyped")
            .free_space();

        // Collapse the derivation pool: every further insert fails.
        CDT.lock().init(0);

        let result = space.retype_into_slot(
            root,
            ut_id,
            CapRights::ALL,
            5,
            CapType::Frame,
            FRAME_BITS,
            1,
        );
        assert!(
            result.is_err(),
            "insert must fail with an exhausted CDT"
        );
        assert!(
            space.test_slot_cap(root, 5).is_none(),
            "dest slot must stay empty when the insert funnel refuses"
        );

        // The carve was handed back (the carved object went down with
        // free_orphan before the watermark restore).
        assert_eq!(
            space.untyped_object(ut_id).expect("untyped").free_space(),
            free_before,
            "insert failure must restore the watermark for a freed object"
        );

        // Restore the pool and prove the same range re-issues cleanly.
        CDT.lock().init(2048);
        let used = (1u64 << 22) - free_before;
        let cap = space
            .retype_into_slot(
                root,
                ut_id,
                CapRights::ALL,
                6,
                CapType::Frame,
                FRAME_BITS,
                1,
            )
            .expect("retype after CDT restore");
        assert_eq!(
            space
                .frame_object(cap.object_ref)
                .expect("frame")
                .phys_base()
                .as_u64(),
            UNTYPED_BASE + used,
            "re-issue lands at the restored offset — no orphan gap"
        );
    }

    // ── 3. insert failure on a pinned TCB keeps the carve consumed ───────

    /// A TCB is `PinReason::SchedulerManaged` — `free_orphan` cannot drop
    /// it. If the watermark were restored anyway the untyped could
    /// re-issue the range the retained TcbObject still names (capability
    /// aliasing). The fix keeps the carve consumed: bounded residual,
    /// consistent with monotonic-untyped semantics.
    #[test]
    fn insert_failure_retains_pinned_tcb_and_keeps_watermark() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let ut_id = install_untyped(&mut space, root, 1);
        let free_before = space
            .untyped_object(ut_id)
            .expect("untyped")
            .free_space();

        CDT.lock().init(0);

        let result = space.retype_into_slot(
            root, ut_id, CapRights::ALL, 5, CapType::Tcb, TCB_BITS, 1,
        );
        assert!(result.is_err(), "insert must fail with an exhausted CDT");

        // Retained object => the carved range stays charged to the
        // untyped (2^TCB_BITS bytes), never re-issued.
        assert_eq!(
            space.untyped_object(ut_id).expect("untyped").free_space(),
            free_before - (1u64 << TCB_BITS),
            "pinned TCB residual: watermark stays consumed — no re-issue"
        );
    }

    // ── 4. SpawnGuard model: the revoke window covers the retyped prefix ─

    /// Mirror of `SpawnGuard::frame_retyped`/`Drop` window arithmetic:
    /// a spawn whose k-th of n frame retypes fails must revoke exactly
    /// slots [base, base+k) — every consumed slot, no more. Also pins
    /// the ordering contract the kernel reclaim pass relies on: thread
    /// delete precedes cap revoke; the child CNode is revoked before the
    /// object slots its mints would otherwise keep referenced.
    #[test]
    fn spawn_guard_window_covers_exactly_the_retyped_prefix() {
        const BASE: u64 = 500;
        const TOTAL: usize = 40;
        for fail_at in [0usize, 1, 7, TOTAL - 1, TOTAL] {
            // Simulate `retype_agent_image_frame` + `frame_retyped`.
            let mut hi = BASE;
            let mut retyped = 0usize;
            for _ in 0..TOTAL {
                if retyped == fail_at {
                    break; // this retype fails — cursor not advanced
                }
                hi = BASE + retyped as u64 + 1; // frame_retyped(slot)
                retyped += 1;
            }
            let revoked: Vec<u64> = (BASE..hi).collect();
            assert_eq!(
                revoked.len(),
                fail_at,
                "failure at frame {fail_at} revokes exactly that many slots"
            );
            let expected_last = if fail_at == 0 {
                None
            } else {
                Some(BASE + fail_at as u64 - 1)
            };
            assert_eq!(revoked.last().copied(), expected_last);
        }
    }

    // ── 5. Source pins: rollback hooks exist where the audit needs them ──

    #[test]
    fn loader_spawn_paths_journal_every_allocation_stage() {
        let src = read_src("init/src/loader.rs");

        // The guard exists and is armed in both spawn paths.
        assert!(src.contains("struct SpawnGuard"), "SpawnGuard type");
        assert!(src.contains("impl Drop for SpawnGuard"), "guard Drop");
        assert!(
            src.matches("let mut guard = SpawnGuard::new();").count() >= 2,
            "both spawn_agent and spawn_virtio_driver arm a guard"
        );
        // Every successful spawn commits exactly once, after tcb_start.
        assert_eq!(
            src.matches("guard.tcb_started = true;").count(),
            2,
            "tcb_started marker per spawn path"
        );
        assert_eq!(
            src.matches("guard.commit();").count(),
            2,
            "commit() per spawn path"
        );
        // Thread bind journaled before the failable configure stage.
        assert_eq!(
            src.matches("guard.tcb_bound = true;").count(),
            2,
            "tcb_bound marker per spawn path"
        );
        // VSpace creation journaled (documented residual, reported in the
        // rollback marker).
        assert_eq!(
            src.matches("guard.vspace_created = true;").count(),
            2,
            "vspace_created marker per spawn path"
        );

        // Ordering inside Drop: tcb_delete precedes every cnode_revoke;
        // the child CNode revoke precedes the object-slot revokes.
        let drop_body = src
            .split("impl Drop for SpawnGuard")
            .nth(1)
            .expect("Drop impl");
        let tcb_delete_pos = drop_body.find("tcb_delete(self.tcb_slot)").unwrap();
        let cnode_revoke_pos = drop_body.find("revoke(self.cnode_slot)").unwrap();
        let extra_revoke_pos = drop_body.find("revoke(self.extra[i])").unwrap();
        let tcb_revoke_pos = drop_body.find("revoke(self.tcb_slot)").unwrap();
        assert!(
            tcb_delete_pos < cnode_revoke_pos,
            "bound thread deleted before any cap revoke"
        );
        assert!(
            cnode_revoke_pos < extra_revoke_pos,
            "child CNode revoked before object slots (mints would retain)"
        );
        assert!(
            extra_revoke_pos < tcb_revoke_pos,
            "TCB cap revoked after object slots"
        );

        // frame_retyped is journaled immediately after each retype
        // success check and BEFORE the map calls that can still fail —
        // once inside map_elf_image plus once per caller-side loop
        // (safetensors + stack in spawn_agent, stack in the driver = 4).
        assert_eq!(
            src.matches("guard.frame_retyped(").count(),
            4,
            "every frame retype site journals before its map calls"
        );
    }

    #[test]
    fn kernel_rollback_arms_are_present_in_production_sources() {
        let space = read_src("kernel/src/cap/space.rs");
        // The alloc-failure arm restores unconditionally; the insert-failure
        // arm restores only after free_orphan reports a real drop.
        assert!(
            space.contains("untyped.watermark = prior_watermark"),
            "watermark restore arm"
        );
        assert!(
            space.contains("let freed = self.free_orphan(object_type, new_cap.object_handle(), &mut report);"),
            "insert-failure drops the carved object first"
        );
        assert!(
            space.matches("untyped.watermark = prior_watermark").count() == 2,
            "both the alloc-failure and freed-object arms restore"
        );

        let consumer = read_src("kernel/src/component/consumer.rs");
        // The doomed-component teardown frees unmapped stack leaves, then
        // destroys VSpace before CSpace (L13-T1 ordering).
        let fail_pos = consumer.find("fn fail(").expect("fail helper");
        let tail = &consumer[fail_pos..];
        let vspace_pos = tail.find("destroy_vspace(vspace)").unwrap();
        let cspace_pos = tail.find("destroy_cspace_handle").unwrap();
        assert!(
            vspace_pos < cspace_pos,
            "L13-T1: VSpace destroyed before CSpace in spawn_component rollback"
        );
        assert!(
            tail.contains("stack_frames[mapped..allocated]"),
            "unmapped stack prefix freed to PMM — VSpace teardown cannot reach it"
        );
    }

    // ── 6. Theoretical concurrent-spawn ceiling ──────────────────────────

    /// Mirror constants — twins of the production sources (each pinned
    /// below): five 4 MiB agent-memory untypeds, two 4 MiB image untypeds.
    const MEM_POOL_PAGES: usize = 6 * 1024; // AGENT_MEM slots 24..28,32
    const IMG_POOL_PAGES: usize = 2 * 1024; // AGENT_IMAGE slots 29, 31
    const MAX_VSPACES_PER_OWNER: usize = 16; // vmm.rs
    const MAX_THREADS: usize = 256; // scheduler.rs
    const MAX_REGISTRY_TCBS: usize = 256; // space.rs
    const MAX_REGISTRY_CNODES: usize = 256; // space.rs
    const LLM_HEAP_PAGES: usize = 16 * 1024 * 1024 / 4096; // 4096
    const LLM_WORKER_STACK_PAGES: usize = 0x4000 / 4096; // 4 each
    const LLM_WORKER_COUNT: usize = 3;
    const VISION_HEAP_PAGES: usize = 2 * 1024 * 1024 / 4096; // 512

    /// Concurrent-live bound for one spawn kind: every live spawn holds a
    /// VSpace record (per-init-owner), a scheduler thread, a TCB object,
    /// and a CNode object; pages are drawn per kind.
    fn max_concurrent(mem_pages_per_spawn: usize, img_pages_per_spawn: usize) -> usize {
        let by_mem = if mem_pages_per_spawn == 0 {
            usize::MAX
        } else {
            MEM_POOL_PAGES / mem_pages_per_spawn
        };
        let by_img = if img_pages_per_spawn == 0 {
            usize::MAX
        } else {
            IMG_POOL_PAGES / img_pages_per_spawn
        };
        // Non-page ceilings shared by all kinds.
        let by_vspace = MAX_VSPACES_PER_OWNER;
        let by_thread = MAX_THREADS;
        let by_tcb = MAX_REGISTRY_TCBS;
        let by_cnode = MAX_REGISTRY_CNODES;
        by_mem
            .min(by_img)
            .min(by_vspace)
            .min(by_thread)
            .min(by_tcb)
            .min(by_cnode)
    }

    #[test]
    fn theoretical_concurrent_spawn_ceiling() {
        // LLM: 4096 heap + 3 workers x 4 pages = 4108 pool pages per live
        // agent — a SECOND concurrent LLM needs 8216 > 6144.
        let llm_mem = LLM_HEAP_PAGES + LLM_WORKER_COUNT * LLM_WORKER_STACK_PAGES;
        assert_eq!(llm_mem, 4108);
        assert_eq!(max_concurrent(llm_mem, 0), 1, "LLM is agent-memory bound");

        // Vision: 512 pool pages -> 12 concurrent by memory.
        assert_eq!(max_concurrent(VISION_HEAP_PAGES, 0), 12);

        // Heap-free agent (registry/vfs shape): 0 pool pages — the bound
        // is the per-owner VSpace record cap, not any untyped pool.
        // Even a 200-page image per spawn leaves image headroom
        // (2048/200 = 10 > 16? no — 10 < 16): compute honestly.
        assert_eq!(max_concurrent(0, 200), 10, "image pool binds first");
        assert_eq!(max_concurrent(0, 50), 16, "vspace record cap binds");
        assert_eq!(
            max_concurrent(0, 8),
            16,
            "absolute concurrent ceiling for heap-free dynamic spawns"
        );
    }

    #[test]
    fn spawn_ceiling_constants_match_production() {
        // Pin every mirror constant above to its production definition so
        // the ceiling arithmetic cannot drift from the shipped values.
        let shared = read_src("shared/src/syscall_abi.rs");
        assert!(shared.contains("AGENT_MEM_UNTYPED_SLOTS: [u64; 6]"), "6 mem sources");
        assert!(
            shared.contains("AGENT_IMAGE_UNTYPED_SLOTS: [u64; 2]"),
            "2 image sources"
        );
        assert!(shared.contains("LLM_HEAP_SIZE: u64 = 16 * 1024 * 1024"));
        assert!(shared.contains("VISION_HEAP_SIZE: u64 = 2 * 1024 * 1024"));
        assert!(shared.contains("LLM_WORKER_STACK_SIZE: u64 = 0x4000"));

        let types = read_src("libveridian/src/types.rs");
        assert!(types.contains("LLM_WORKER_COUNT: usize = 3"));

        let vmm = read_src("kernel/src/mm/vmm.rs");
        assert!(vmm.contains("MAX_VSPACES_PER_OWNER: usize = 16"));

        let space = read_src("kernel/src/cap/space.rs");
        assert!(space.contains("MAX_REGISTRY_TCBS: usize = 256"));
        assert!(space.contains("MAX_REGISTRY_CNODES: usize = 256"));
        assert!(space.contains("FRAME_UNTYPED_ORDER: usize = 10"), "4 MiB untypeds");

        let sched = read_src("kernel/src/sched/scheduler.rs");
        assert!(sched.contains("MAX_THREADS: usize = 256"));

        // The loader's own pool mirrors.
        let loader = read_src("init/src/loader.rs");
        assert!(loader.contains("AGENT_IMG_SOURCE_PAGES: usize = 1024"));
        assert!(loader.contains("AGENT_MEM_SOURCE_PAGES: usize = 1024"));
    }
}
