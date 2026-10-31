//! LANE-09 (memory-mm) round-5 — vspace create→map→destroy PMM conservation.
//!
//! Companion to the live QEMU probe `lane09-vspace-cycle-probe`
//! (kernel/src/mm/vspace_cycle_probe.rs; gate `-Markers
//! lane09-vspace-cycle -KernelFeatures lane09-vspace-cycle-probe`).
//!
//! The audit question this round: does `SYS_VSPACE_DESTROY` (=70) — and
//! the pending-exit/orphan paths that reach the same
//! `destroy_vspace_reclaim` — return a VSpace's page-table frames and
//! mapped leaf frames to the PMM free lists? If not, every kill/re-run
//! bleeds frames until the pool dies. The answer is yes for
//! non-cap-owned leaves + all tables + the PML4; the mirror model below
//! proves the reclaim math (each non-shared, non-cap-owned leaf freed
//! exactly once per cycle) and pins the two shared-frame skips:
//!
//!   * telemetry leaf — kernel-owned frame mapped into every VSpace,
//!     skipped by VA (`va == TELEMETRY_USER_VA`);
//!   * gcp-exec mailbox leaf — kernel-owned frame mapped into every
//!     VSpace on `gcp-serial,gcp-exec` builds, skipped by PHYS
//!     (`leaf_phys == gcp_exec_mbox::phys_frame()`). The r5 bug this
//!     closes: the walk freed it to the PMM while it stayed mapped in
//!     every other live VSpace — an over-free (aliasing), not a leak.
//!
//! Residual (structural, pinned honestly): leaves inside a live
//! untyped's range and live FrameObjects are cap-owned — the destroy
//! walk never frees them, and the untyped watermark is monotonic
//! (`reap-freed=0`, lane09 round-4): carved bytes return only on a
//! whole-untyped free, and init's pools never die.
//!
//! Production page-table derefs are not compiled on host; the flat
//! (root, va) → phys TRANSLATIONS model stands in for the nested walk
//! and `take_free_log` is the free-side ledger. Software-model +
//! production-source evidence only — no hardware claim.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle, OWNER_ROOT_NONE};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::cap::untyped::UntypedMemory;
    use crate::mm::address::{PhysAddr, VirtAddr};
    use crate::mm::pmm::PMM;
    use crate::mm::vmm::{self, PageTableManager};
    use crate::sched::scheduler;
    use std::collections::BTreeMap;

    use crate::test_sync::SHARED_STATE as TEST_LOCK;

    // ── Fixtures (same shape as mm_spawn_rollback) ─────────────────────

    fn read_src(rel: &str) -> String {
        std::fs::read_to_string(format!(
            "{}/../../../{}",
            env!("CARGO_MANIFEST_DIR"),
            rel
        ))
        .unwrap_or_else(|e| panic!("read {rel}: {e}"))
        .replace("\r\n", "\n")
    }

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

    fn fresh_space() -> (Box<CapabilitySpace>, u64) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        vmm::reset_vspaces();
        scheduler::reset_pending_exits();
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

    const UNTYPED_BASE: u64 = 0xA0_0000;
    const MAP_BASE: u64 = 0x0000_5000_0000;
    /// Twin of veridian_shared::gcp_exec::GCP_EXEC_USER_VA (the shared
    /// constant is not mounted in this crate — pinned by source below).
    const GCP_EXEC_USER_VA: u64 = 0x7FFF_FF01_0000;

    fn install_untyped(space: &mut CapabilitySpace, root: u64, slot: usize) -> u64 {
        let ut = UntypedMemory::new_owned(PhysAddr::new(UNTYPED_BASE), 22, 10);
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

    fn freed_set() -> Vec<u64> {
        PMM.lock()
            .take_free_log()
            .iter()
            .filter(|(_, _, r)| r.is_ok())
            .map(|(a, _, _)| a.as_u64())
            .collect()
    }

    // ── 1. Repeated create→map→destroy cycles: exact conservation ──────

    /// The live probe's mirror: N cycles of register→map K→destroy must
    /// free each non-shared leaf exactly once — the per-cycle
    /// free-frame delta is zero. A leaked leaf (never logged) or a
    /// wrongly freed shared frame (extra log entry) both fail.
    #[test]
    fn create_map_destroy_cycles_conserve_the_free_ledger() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, _root) = fresh_space();

        const CYCLES: usize = 8;
        const LEAVES: usize = 6;
        let tele_phys = PhysAddr::new(0x00E0_0000); // armed telemetry frame
        let mut ledger: BTreeMap<u64, usize> = BTreeMap::new();

        for i in 0..CYCLES {
            let root = PhysAddr::new(0x0300_0000 + (i as u64) * 0x10_0000);
            assert!(
                vmm::register_vspace(root, OWNER_ROOT_NONE),
                "cycle {i}: register"
            );
            let mut pt = PageTableManager::new_for_process(root);
            // The shared telemetry leaf every create_new_vspace installs.
            pt.map_page(VirtAddr::new(vmm::TELEMETRY_USER_VA), tele_phys);
            let mut mapped = Vec::new();
            for k in 0..LEAVES {
                let phys = PhysAddr::new(0x0090_0000 + ((i * LEAVES + k) as u64) * 0x1000);
                pt.map_page(VirtAddr::new(MAP_BASE + (k as u64) * 4096), phys);
                mapped.push(phys);
            }
            let _ = PMM.lock().take_free_log();
            vmm::destroy_vspace(root, &mut space);
            let freed = freed_set();
            assert_eq!(
                freed.len(),
                LEAVES,
                "cycle {i}: exactly the {LEAVES} leaves must free — freed {freed:#x?}"
            );
            for phys in &mapped {
                assert_eq!(
                    freed.iter().filter(|p| *p == &phys.as_u64()).count(),
                    1,
                    "cycle {i}: leaf {:#x} freed exactly once", phys.as_u64()
                );
                *ledger.entry(phys.as_u64()).or_insert(0) += 1;
            }
            assert!(
                !freed.contains(&tele_phys.as_u64()),
                "cycle {i}: shared telemetry frame must never reclaim"
            );
            assert!(
                !vmm::vspace_is_registered(root),
                "cycle {i}: the record is released with the reclaim"
            );
        }
        // Cross-cycle ledger: every leaf freed exactly once, none lost,
        // none double-freed — the kill/re-run stability claim.
        assert_eq!(ledger.len(), CYCLES * LEAVES);
        assert!(ledger.values().all(|n| *n == 1));
    }

    /// A second destroy of the same root is a no-op — the kill path's
    /// pending-exit reaper and the orphan sweep can both arrive; the
    /// claim/record-release pair means only the first reclaims.
    #[test]
    fn repeated_destroy_of_dead_vspace_reclaims_nothing() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, _root) = fresh_space();

        let root = PhysAddr::new(0x0330_0000);
        let leaf = PhysAddr::new(0x00A0_0000);
        assert!(vmm::register_vspace(root, OWNER_ROOT_NONE));
        PageTableManager::new_for_process(root).map_page(VirtAddr::new(MAP_BASE), leaf);

        vmm::destroy_vspace(root, &mut space);
        let _ = PMM.lock().take_free_log();

        // Owner-exact destroy on the released record must refuse —
        // SYS_VSPACE_DESTROY's re-entrant/replay case frees nothing.
        let owner = ObjectHandle {
            id: 7,
            generation: 1,
        };
        assert!(
            !vmm::destroy_vspace_owned(root, owner, &mut space),
            "destroy on a released record must refuse (claim requires it)"
        );
        // The unregistered `destroy_vspace` path (create-rollback class)
        // also sees no record to claim and frees nothing.
        vmm::destroy_vspace(root, &mut space);
        let freed = freed_set();
        assert!(
            freed.is_empty(),
            "second/third destroy frees nothing — {freed:#x?}"
        );
    }

    // ── 2. Shared kernel leaves: never reclaimed ───────────────────────

    /// The r5 fix, modelled: the exec-mailbox frame is skipped by PHYS
    /// (production keys on the live `gcp_exec_mbox::phys_frame()`, not
    /// the VA — a private leaf at the mailbox VA still frees normally,
    /// and an absent mailbox (phys 0) skips nothing).
    #[test]
    fn gcp_mailbox_leaf_skip_is_phys_keyed() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, _root) = fresh_space();

        let mbox_phys = PhysAddr::new(0x00B0_0000);
        let private_phys = PhysAddr::new(0x00B1_0000);
        let normal_phys = PhysAddr::new(0x00B2_0000);

        // (a) Armed mailbox: its leaf is skipped; siblings still free.
        vmm::set_gcp_mbox_phys_for_test(mbox_phys.as_u64());
        let root1 = PhysAddr::new(0x0340_0000);
        assert!(vmm::register_vspace(root1, OWNER_ROOT_NONE));
        let mut pt = PageTableManager::new_for_process(root1);
        pt.map_page(VirtAddr::new(GCP_EXEC_USER_VA), mbox_phys);
        pt.map_page(VirtAddr::new(MAP_BASE), normal_phys);
        let _ = PMM.lock().take_free_log();
        vmm::destroy_vspace(root1, &mut space);
        let freed = freed_set();
        assert_eq!(
            freed,
            vec![normal_phys.as_u64()],
            "armed mailbox frame must survive destroy — the r5 bug freed it"
        );

        // (b) Phys-keyed, not VA-keyed: a PRIVATE frame mapped at the
        // mailbox VA while another phys is armed still reclaims.
        let root2 = PhysAddr::new(0x0341_0000);
        assert!(vmm::register_vspace(root2, OWNER_ROOT_NONE));
        PageTableManager::new_for_process(root2)
            .map_page(VirtAddr::new(GCP_EXEC_USER_VA), private_phys);
        let _ = PMM.lock().take_free_log();
        vmm::destroy_vspace(root2, &mut space);
        let freed = freed_set();
        assert_eq!(
            freed,
            vec![private_phys.as_u64()],
            "a private leaf at the mailbox VA must free normally"
        );

        // (c) Absent mailbox (phys_frame()==0): nothing is skipped —
        // even the would-be mailbox phys reclaims.
        vmm::set_gcp_mbox_phys_for_test(0);
        let root3 = PhysAddr::new(0x0342_0000);
        assert!(vmm::register_vspace(root3, OWNER_ROOT_NONE));
        PageTableManager::new_for_process(root3)
            .map_page(VirtAddr::new(GCP_EXEC_USER_VA), mbox_phys);
        let _ = PMM.lock().take_free_log();
        vmm::destroy_vspace(root3, &mut space);
        let freed = freed_set();
        assert_eq!(
            freed,
            vec![mbox_phys.as_u64()],
            "no armed mailbox => the phys is an ordinary leaf"
        );
    }

    // ── 3. Cap-owned leaves: never double-accounted to the PMM ─────────

    /// The init-spawn shape: ELF/stack frames are carved from the frame
    /// untyped (ParentRef::Untyped) — the destroy walk must NOT free
    /// them (the untyped owns the range; the object dies via cap
    /// reclaim). Both cap_owns_phys arms are exercised: a live
    /// FrameObject at the leaf phys, and a leaf merely INSIDE a live
    /// untyped's range with no FrameObject minted yet.
    #[test]
    fn cap_owned_leaves_are_skipped_not_freed() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let ut_id = install_untyped(&mut space, root, 1);

        // Carve one real FrameObject out of the untyped.
        let frame_cap = space
            .retype_into_slot(root, ut_id, CapRights::ALL, 5, CapType::Frame, 12, 1)
            .expect("frame retype");
        let frame_phys = space
            .frame_object(frame_cap.object_ref)
            .expect("frame object")
            .phys_base();
        assert_eq!(frame_phys, PhysAddr::new(UNTYPED_BASE));

        let inside_untyped_no_object = PhysAddr::new(UNTYPED_BASE + 0x3000);
        let pmm_owned_leaf = PhysAddr::new(0x0200_0000);

        let root_vs = PhysAddr::new(0x0350_0000);
        assert!(vmm::register_vspace(root_vs, OWNER_ROOT_NONE));
        let mut pt = PageTableManager::new_for_process(root_vs);
        pt.map_page(VirtAddr::new(MAP_BASE), frame_phys);
        pt.map_page(VirtAddr::new(MAP_BASE + 0x1000), inside_untyped_no_object);
        pt.map_page(VirtAddr::new(MAP_BASE + 0x2000), pmm_owned_leaf);

        let _ = PMM.lock().take_free_log();
        vmm::destroy_vspace(root_vs, &mut space);
        let freed = freed_set();
        assert_eq!(
            freed,
            vec![pmm_owned_leaf.as_u64()],
            "only the non-cap-owned leaf frees — FrameObject and \
             untyped-range leaves stay with their owner"
        );
    }

    // ── 4. Production wiring pins ──────────────────────────────────────

    /// Source gate: the reclaim walk's skip set and free discipline, so
    /// the mirror cannot silently drift. Mutation criteria:
    ///   * drop the gcp_mbox_phys read or the phys-keyed continue → the
    ///     shared mailbox frame frees again (the r5 bug);
    ///   * reorder cap_owns_phys before the leaf_phys extract → gate
    ///     fails;
    ///   * drop any of the four table frees or the leaf free → the
    ///     per-cycle conservation test's premise breaks.
    ///   * drop the probe marker's pmm-free field → the QEMU gate loses
    ///     the per-destroy before/after counter.
    #[test]
    fn destroy_reclaim_production_wiring_is_pinned_by_source() {
        let vmm_src = read_src("kernel/src/mm/vmm.rs");

        let reclaim_start = vmm_src
            .find("fn destroy_vspace_reclaim")
            .expect("reclaim body present");
        let reclaim = &vmm_src[reclaim_start..];

        // Shared-leaf skips: telemetry by VA, mailbox by live phys.
        let tele = reclaim
            .find("va == TELEMETRY_USER_VA")
            .expect("telemetry VA-keyed skip");
        let mbox_read = reclaim
            .find("crate::gcp_exec_mbox::phys_frame()")
            .expect("live mailbox phys read");
        let mbox_skip = reclaim
            .find("gcp_mbox_phys != 0 && leaf_phys.as_u64() == gcp_mbox_phys")
            .expect("phys-keyed mailbox skip");
        let leaf_extract = reclaim
            .find("let leaf_phys = PhysAddr::new(leaf & PTE_ADDR_MASK)")
            .expect("leaf phys extraction");
        let cap_gate = reclaim
            .find("cap_owns_phys(leaf_phys)")
            .expect("cap-ownership gate");
        assert!(
            tele < leaf_extract && leaf_extract < mbox_skip && mbox_skip < cap_gate,
            "skip order must be: telemetry-VA → leaf_phys → mailbox-phys → cap gate"
        );
        // The mailbox phys is read ONCE before the walk (hoisted), not
        // re-read per leaf.
        assert_eq!(
            reclaim.matches("crate::gcp_exec_mbox::phys_frame()").count(),
            1,
            "one hoisted read — not a per-leaf call"
        );
        assert!(mbox_read < tele, "phys read is hoisted ahead of the walk");

        // Reclaim math: one leaf free plus all four table-level frees.
        for pat in [
            "pmm.lock().free(leaf_phys, 0)",
            "pmm.lock().free(pt_phys, 0)",
            "pmm.lock().free(pd_phys, 0)",
            "pmm.lock().free(pdpt_phys, 0)",
            "pmm.lock().free(root, 0)",
        ] {
            assert!(reclaim.contains(pat), "missing reclaim free: {pat}");
        }

        // The per-destroy probe marker carries the PMM before/after
        // counter the spawn+kill evidence needs.
        assert!(
            reclaim.contains("pmm-free={}"),
            "destroy marker must print the PMM free-frame counter"
        );
        assert!(
            reclaim.contains("report.leaf_frames") && reclaim.contains("report.table_frames"),
            "destroy marker must carry the reclaim report"
        );

        // The live probe is wired: module, feature, call site.
        let mod_src = read_src("kernel/src/mm/mod.rs");
        assert!(mod_src.contains("pub mod vspace_cycle_probe"));
        let main_src = read_src("kernel/src/main.rs");
        assert!(main_src.contains("mm::vspace_cycle_probe::run()"));
        let cargo = read_src("kernel/Cargo.toml");
        assert!(cargo.contains("lane09-vspace-cycle-probe"));

        // The shared constant the mirror twins.
        let shared = read_src("shared/src/gcp_exec.rs");
        assert!(shared.contains("pub const GCP_EXEC_USER_VA: u64 = 0x7FFF_FF01_0000"));
    }

    /// The syscall-side wiring: SYS_VSPACE_DESTROY (=70) reaches the
    /// owner-exact destroy, and TCB_DELETE's last-tenant path hands the
    /// VSpace to the pending-exit reaper — the two entry points the
    /// audit traced.
    #[test]
    fn destroy_entrypoints_pinned_by_source() {
        let mod_src = read_src("kernel/src/syscall/mod.rs");
        let arm_start = mod_src
            .find("SYS_VSPACE_DESTROY =>")
            .expect("SYS_VSPACE_DESTROY arm");
        let arm_end = mod_src[arm_start..]
            .find("SYS_IOPORT_ENABLE =>")
            .map(|i| arm_start + i)
            .expect("next arm");
        let arm = &mod_src[arm_start..arm_end];
        assert!(
            arm.contains("destroy_vspace_owned(root, caller_root)"),
            "SYS_VSPACE_DESTROY must call the owner-exact destroy"
        );

        let abi = read_src("kernel/src/syscall/abi.rs");
        assert!(abi.contains("pub const SYS_VSPACE_DESTROY: u64 = 70"));

        let sched = read_src("kernel/src/sched/scheduler.rs");
        assert!(
            sched.contains("destroy_vspace_registered(vspace)"),
            "pending-exit reaper must destroy the dead tenant's VSpace"
        );
        let sweep = read_src("kernel/src/mm/vmm.rs");
        assert!(
            sweep.contains("destroy_vspace_orphan(root, owner)"),
            "dead-owner sweep must destroy orphaned VSpaces"
        );
    }
}
