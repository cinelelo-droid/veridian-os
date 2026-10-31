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
<<<<<<< HEAD
//!    the agent-memory pool (5120 pages) for heap-carrying kinds.
=======
//!    the agent-memory pool (6144 pages) for heap-carrying kinds.
>>>>>>> integration/native-alpha
//!    Software-model + production-code evidence only — no hardware claim.

#[cfg(test)]
mod tests {
<<<<<<< HEAD
    use crate::cap::capability::{CapRights, CapType, Capability};
=======
    use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle};
>>>>>>> integration/native-alpha
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::cap::untyped::UntypedMemory;
    use crate::mm::address::{PhysAddr, VirtAddr};
    use crate::mm::pmm::PMM;
    use crate::mm::vmm::{self, PageTableManager};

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
<<<<<<< HEAD
        assert_eq!(
            src.matches("guard.commit();").count(),
            2,
            "commit() per spawn path"
        );
        // Thread bind journaled before the failable configure stage.
        assert_eq!(
            src.matches("guard.tcb_bound = true;").count(),
            2,
=======
        // Twice for SpawnGuard (spawn_agent + spawn_virtio_driver) plus
        // once for the DynSpawnGuard dynamic `run` path.
        assert_eq!(
            src.matches("guard.commit();").count(),
            3,
            "commit() per spawn path"
        );
        // Thread bind journaled before the failable configure stage.
        // DynSpawnGuard journals the same marker on the `run` path.
        assert_eq!(
            src.matches("guard.tcb_bound = true;").count(),
            3,
>>>>>>> integration/native-alpha
            "tcb_bound marker per spawn path"
        );
        // VSpace creation journaled (documented residual, reported in the
        // rollback marker).
<<<<<<< HEAD
        assert_eq!(
            src.matches("guard.vspace_created = true;").count(),
            2,
=======
        // DynSpawnGuard journals the same marker on the `run` path.
        assert_eq!(
            src.matches("guard.vspace_created = true;").count(),
            3,
>>>>>>> integration/native-alpha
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
<<<<<<< HEAD
    const MEM_POOL_PAGES: usize = 5 * 1024; // AGENT_MEM slots 24..28
=======
    const MEM_POOL_PAGES: usize = 6 * 1024; // AGENT_MEM slots 24..28,32
>>>>>>> integration/native-alpha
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
<<<<<<< HEAD
        // agent — a SECOND concurrent LLM needs 8216 > 5120.
=======
        // agent — a SECOND concurrent LLM needs 8216 > 6144.
>>>>>>> integration/native-alpha
        let llm_mem = LLM_HEAP_PAGES + LLM_WORKER_COUNT * LLM_WORKER_STACK_PAGES;
        assert_eq!(llm_mem, 4108);
        assert_eq!(max_concurrent(llm_mem, 0), 1, "LLM is agent-memory bound");

<<<<<<< HEAD
        // Vision: 512 pool pages -> 10 concurrent by memory.
        assert_eq!(max_concurrent(VISION_HEAP_PAGES, 0), 10);
=======
        // Vision: 512 pool pages -> 12 concurrent by memory.
        assert_eq!(max_concurrent(VISION_HEAP_PAGES, 0), 12);
>>>>>>> integration/native-alpha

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
<<<<<<< HEAD
        assert!(shared.contains("AGENT_MEM_UNTYPED_SLOTS: [u64; 5]"), "5 mem sources");
=======
        assert!(shared.contains("AGENT_MEM_UNTYPED_SLOTS: [u64; 6]"), "6 mem sources");
>>>>>>> integration/native-alpha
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

    // ── 7. SYS_VSPACE_DESTROY — a failed spawn leaves zero records ─────

    /// SpawnGuard step-7 model on the REAL `CapabilitySpace`: the doomed
    /// VSpace's registry record is released by the owner-exact destroy
    /// (`SYS_VSPACE_DESTROY` → `destroy_vspace_owned`) AFTER every cap
    /// revoke — each revoke drives the production
    /// `unmap_frame_translations`, which pins the still-live record while
    /// it removes the leaf PTE. The pin/claim interlock makes the order
    /// load-bearing: a held walk pin refuses a destroy, a set `destroying`
    /// flag refuses a pin — so destroying first would flip every leaf
    /// frame's revoke to RETAINED (bounded-orphan residual), exactly the
    /// hazard step 7's position avoids.
    #[test]
    fn failed_spawn_leaves_zero_vspace_records() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        vmm::reset_vspaces();
<<<<<<< HEAD
=======
        let root_h = space
            .test_handle_for(CapType::CNode, root)
            .expect("live root handle");
>>>>>>> integration/native-alpha
        // The record owner must be NONZERO: owner 0 is the model's
        // exempt unattributed class and bypasses the per-owner quota,
        // which would make the 18-cycle run below prove nothing about
        // quota reclamation. `root` stays the cap-space owner for the
        // staged frame/mapping/revoke calls; `OWNER` is only the owner
        // field stamped on the doomed record (init's CSpace root in
        // production is likewise nonzero).
<<<<<<< HEAD
        const OWNER: u64 = 0x1A7E;
=======
        const OWNER: ObjectHandle = ObjectHandle {
            id: 0x1A7E,
            generation: 1,
        };
>>>>>>> integration/native-alpha

        // MAX_VSPACES_PER_OWNER + 2 independent failed spawns — each
        // must return the registry to EMPTY so a retry loop never drains
        // the 16-per-owner quota (the pre-fix residual bound). Past 16,
        // ANY per-attempt record leak would flip a later register_vspace
        // to false, so a clean run of 18 IS the sequential
        // quota-reclamation proof the QEMU probe mirrors live.
        for attempt in 0..(vmm::MAX_VSPACES_PER_OWNER as u64 + 2) {
            let doomed = PhysAddr::new(0x0303_0000 + attempt * 0x10_0000);
            // `vspace_create`: the record is owned by init's CSpace root.
            assert!(
                vmm::register_vspace(doomed, OWNER),
                "attempt {attempt}: register must succeed — a leaked                  record would exhaust the 16-owner quota by now"
            );

            // One ELF-page frame staged into the doomed VSpace — a real
            // frame cap init holds in the frame window, with the mapping
            // recorded on the FrameObject exactly like SYS_VSPACE_MAP_FRAME.
            let slot = 500usize;
            let leaf_va = 0x0000_0040_0000u64;
            let id = space
                .test_create_frame_typed(root, slot, CapType::Frame, root)
                .expect("stage ELF frame");
            let phys = space.frame_object(id).expect("frame").phys_base();
            PageTableManager::new_for_process(doomed)
                .map_page(VirtAddr::new(leaf_va), phys);
            assert!(
                space
                    .frame_object_mut(id)
                    .expect("frame")
<<<<<<< HEAD
                    .add_mapping(doomed, leaf_va, 0, root),
=======
                    .add_mapping(doomed, leaf_va, 0, root_h),
>>>>>>> integration/native-alpha
                "mapping recorded — the table must never be full here"
            );

            // SpawnGuard::drop condensed: the frame-window revoke runs
            // FIRST (production unmap_frame_translations pins the live
            // record), the VSpace destroy LAST.
            space
                .test_revoke_cap(root, slot as u64)
                .expect("revoke staged leaf");

            // The leaf PTE died while the record was live — and the
            // revoke alone never touches the registry record.
            assert_eq!(
                PageTableManager::new_for_process(doomed).translate(VirtAddr::new(leaf_va)),
                None,
                "revoke unmapped the leaf through the live record"
            );
            assert!(
                vmm::vspace_is_registered(doomed),
                "the record outlives the leaf revokes — destroy is step 7"
            );
            assert!(
                !space.cap_owns_phys(phys),
                "the frame object was reclaimed by the revoke"
            );

            // Owner-exact gate: a foreign owner is refused — record stays.
            assert!(
<<<<<<< HEAD
                !vmm::destroy_vspace_owned(doomed, OWNER ^ 0xA5A5, &mut space),
=======
                !vmm::destroy_vspace_owned(
                    doomed,
                    ObjectHandle {
                        id: OWNER.id ^ 0xA5A5,
                        generation: OWNER.generation,
                    },
                    &mut space,
                ),
>>>>>>> integration/native-alpha
                "owner mismatch must refuse — the record is not theirs"
            );
            assert!(vmm::vspace_is_registered(doomed));

            // Step 7: the owning caller's destroy releases the record.
            assert!(
                vmm::destroy_vspace_owned(doomed, OWNER, &mut space),
                "owning caller's destroy must run"
            );

            // The failed spawn left ZERO VSpace records.
            assert!(!vmm::vspace_is_registered(doomed));
            assert_eq!(
                vmm::CREATED_VSPACES.lock().iter().flatten().count(),
                0,
                "attempt {attempt}: failed spawn leaves zero CREATED_VSPACES records"
            );
        }
    }

    /// Companion bound: after MAX_VSPACES_PER_OWNER + 2 sequential
    /// register→destroy cycles (the failed-spawn shape above), the
    /// owner's quota is fully intact — 16 live records still fit and a
    /// 17th is refused, so the quota mechanism itself is verified live
    /// in the same model. Then the live records are destroyed and the
    /// registry returns to empty.
    #[test]
    fn sequential_failed_spawns_leave_owner_quota_intact() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, _root) = fresh_space();
        vmm::reset_vspaces();
        // Nonzero owner again — owner 0 would bypass the quota this
        // test exists to exercise.
<<<<<<< HEAD
        const OWNER: u64 = 0x1A7E;
=======
        const OWNER: ObjectHandle = ObjectHandle {
            id: 0x1A7E,
            generation: 1,
        };
>>>>>>> integration/native-alpha

        // 18 sequential failed-spawn cycles: register under init's owner
        // root, then owner-exact destroy — each returns the record.
        for attempt in 0..(vmm::MAX_VSPACES_PER_OWNER as u64 + 2) {
            let doomed = PhysAddr::new(0x0320_0000 + attempt * 0x10_0000);
            assert!(
                vmm::register_vspace(doomed, OWNER),
                "cycle {attempt}: register must succeed — quota intact so far"
            );
            assert!(
                vmm::destroy_vspace_owned(doomed, OWNER, &mut space),
                "cycle {attempt}: owner-exact destroy must run"
            );
        }
        assert_eq!(vmm::CREATED_VSPACES.lock().iter().flatten().count(), 0);

        // The quota did not drift: a full 16 live records still fit
        // under the same owner, and the 17th is refused — the exact
        // ceiling a real retry-storm of LIVE vspaces must hit.
        let live: Vec<PhysAddr> = (0..vmm::MAX_VSPACES_PER_OWNER as u64)
            .map(|i| PhysAddr::new(0x0330_0000 + i * 0x10_0000))
            .collect();
        for (i, live_root) in live.iter().enumerate() {
            assert!(
                vmm::register_vspace(*live_root, OWNER),
                "live record {i}: 18 sequential failures left the quota intact"
            );
        }
        // Distinct from every live root — a collision would hit the
        // dedup early-true instead of the quota path.
        let seventeenth = PhysAddr::new(0x0500_0000);
        assert!(
            !vmm::register_vspace(seventeenth, OWNER),
            "17th live record must refuse — quota is real, not just drained"
        );

        for live_root in live.iter() {
            assert!(vmm::destroy_vspace_owned(*live_root, OWNER, &mut space));
        }
        assert_eq!(vmm::CREATED_VSPACES.lock().iter().flatten().count(), 0);
    }

    /// The pin/claim interlock the ordering relies on: a walk-pinned
    /// record refuses `destroy_vspace_owned` (the leaf unmaps must
    /// finish first), and the refused destroy frees nothing — the same
    /// call succeeds once the pin drops.
    #[test]
    fn vspace_destroy_refused_while_walk_pinned() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        vmm::reset_vspaces();
<<<<<<< HEAD

        let doomed = PhysAddr::new(0x0311_0000);
        assert!(vmm::register_vspace(doomed, root));
=======
        let root_h = space
            .test_handle_for(CapType::CNode, root)
            .expect("live root handle");

        let doomed = PhysAddr::new(0x0311_0000);
        assert!(vmm::register_vspace(doomed, root_h));
>>>>>>> integration/native-alpha

        // An in-flight unmap_frame_translations holds this pin.
        assert!(vmm::pin_vspace_walk(doomed), "live record pins");
        assert!(
<<<<<<< HEAD
            !vmm::destroy_vspace_owned(doomed, root, &mut space),
=======
            !vmm::destroy_vspace_owned(doomed, root_h, &mut space),
>>>>>>> integration/native-alpha
            "walk-pinned record refuses the destroy claim"
        );
        assert!(
            vmm::vspace_is_registered(doomed),
            "a refused claim leaves the record intact"
        );

        vmm::unpin_vspace_walk(doomed);
        assert!(
<<<<<<< HEAD
            vmm::destroy_vspace_owned(doomed, root, &mut space),
=======
            vmm::destroy_vspace_owned(doomed, root_h, &mut space),
>>>>>>> integration/native-alpha
            "pin released — the destroy now runs"
        );
        assert!(!vmm::vspace_is_registered(doomed));
    }

    /// Source pins for the destroy verb and the step-7 ordering: the ABI
    /// constant, the dispatch arm, the init-side wrapper, and the Drop
    /// position AFTER the frame-window revoke loop.
    #[test]
    fn vspace_destroy_verb_and_ordering_are_pinned() {
        let shared = read_src("shared/src/syscall_abi.rs");
        let kabi = read_src("kernel/src/syscall/abi.rs");
        assert!(
            shared.contains("SYS_VSPACE_DESTROY: u64 = 70"),
            "shared ABI allocates 70 (past the reserved 68-69 DMA block)"
        );
        assert!(
            kabi.contains("SYS_VSPACE_DESTROY: u64 = 70"),
            "kernel ABI twin carries the same number"
        );

        let dispatch = read_src("kernel/src/syscall/mod.rs");
        let arm = dispatch
            .split("SYS_VSPACE_DESTROY =>")
            .nth(1)
            .expect("dispatch arm");
        // The arm ends before the next match pattern.
        // The arm ends at the next match pattern (SYS_IOPORT_ENABLE).
        let arm = arm.split("SYS_IOPORT_ENABLE =>").next().unwrap();
        assert!(
            arm.contains("current_cspace_root()") && arm.contains("parse_vspace_root(frame.rdi)"),
            "owner-exact destroy: caller root gates the claim"
        );
        assert!(
            arm.contains("destroy_vspace_owned(root, caller_root)"),
            "arm routes to the owner-exact vmm entry"
        );

        let vmm_src = read_src("kernel/src/mm/vmm.rs");
        assert!(
            vmm_src.contains("fn destroy_vspace_owned"),
            "owner-exact entry exists next to the orphan sweep entry"
        );

        let runtime = read_src("init/src/runtime.rs");
        assert!(runtime.contains("fn vspace_destroy"), "init wrapper");

        let loader = read_src("init/src/loader.rs");
        // Both spawn paths record the doomed root alongside the flag.
        assert_eq!(
            loader.matches("guard.vspace_root = vspace_phys;").count(),
            2,
            "vspace_root journaled per spawn path"
        );
        let drop_body = loader
            .split("impl Drop for SpawnGuard")
            .nth(1)
            .expect("Drop impl");
        let frame_window_revoke = drop_body
            .find("for slot in self.frame_base..self.frame_hi")
            .expect("frame window revoke loop");
        let destroy_pos = drop_body
            .find("vspace_destroy(self.vspace_root)")
            .expect("step-7 destroy call");
        assert!(
            frame_window_revoke < destroy_pos,
            "SYS_VSPACE_DESTROY runs strictly after every cap revoke"
        );
        assert!(
            drop_body.contains("vspace-destroyed=1")
                && drop_body.contains("vspace-leaked=1"),
            "rollback marker reports destroy vs refused-leak"
        );
        // The drop tallies destroyed vs leaked into the probe counters
        // (the spawn service's post-rollback outcome read).
        assert!(
            loader.contains("ROLLBACK_VSPACE_DESTROYED")
                && loader.contains("ROLLBACK_VSPACE_LEAKED"),
            "rollback outcome counters exist"
        );
        assert_eq!(
            loader.matches("ROLLBACK_VSPACE_DESTROYED.fetch_add").count(),
            1,
            "destroyed arm tallies exactly once"
        );
        assert_eq!(
            loader.matches("ROLLBACK_VSPACE_LEAKED.fetch_add").count(),
            1,
            "leaked arm tallies exactly once"
        );
    }

    /// The scripted QEMU probe is wired where the audit needs it: the
    /// feature exists on both crates, create-disk forwards it to the
    /// init build, the probe runs at the end of init's spawn sequence,
    /// and its verdict marker is assertable on serial.
    #[test]
    fn rollback_probe_is_feature_gated_and_wired() {
        let init_toml = read_src("init/Cargo.toml");
        assert!(
            init_toml.contains("lane09-spawn-rollback-probe"),
            "init feature declared"
        );
        let kernel_toml = read_src("kernel/Cargo.toml");
        assert!(
            kernel_toml.contains("lane09-spawn-rollback-probe"),
            "kernel feature declared (records-live prints)"
        );

        let create_disk = read_src("tools/create-disk.ps1");
        assert!(
            create_disk.contains("lane09-spawn-rollback-probe"),
            "create-disk forwards the feature to the init build"
        );

        let loader = read_src("init/src/loader.rs");
        assert!(
            loader.contains("pub fn spawn_rollback_probe"),
            "probe entry exists"
        );
        assert!(
            loader.contains("PROBE_ATTEMPTS: u64 = 18"),
            "attempt count exceeds MAX_VSPACES_PER_OWNER (=16)"
        );
        assert!(
            loader.contains("verdict=PASS") && loader.contains("verdict=FAIL"),
            "probe verdict markers exist"
        );

        let main = read_src("init/src/main.rs");
        assert!(
            main.contains("spawn_rollback_probe"),
            "_start invokes the probe"
        );

        let gate = read_src("tools/ci-boot-smoke.ps1");
        assert!(
            gate.contains("lane09-rollback"),
            "gate marker profile exists"
        );
        assert!(
            gate.contains("verdict=FAIL"),
            "gate rejects a failed verdict"
        );
    }
}
