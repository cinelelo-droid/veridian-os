//! LANE-09 (memory-mm) — post-map TLB shootdown typed refusal.
//!
//! `PageTableManager::map_page` (`kernel/src/mm/vmm.rs`) installs the
//! leaf PTE, then invalidates it coherently via
//! `flush_vspace_invalidations_batched`. That flush can fail for real
//! (`TlbShootdownError::UnsupportedCpu`, `TimedOut`) and the failure is
//! ring-3 reachable on SMP: SYS_FRAME_MAP / SYS_VSPACE_MAP_FRAME /
//! SYS_VSPACE_MAP_ANON / SYS_FRAME_PROTECT's re-map /
//! SYS_TCB_CONFIGURE's stack provision edit VSpaces that may be ACTIVE
//! on another CPU, and a target CPU parked inside an IRQ-off IrqMutex
//! hold cannot service the IPI for the whole ACK window.
//!
//! Pre-fix the path panicked ("[TLB] map shootdown failed before
//! mapping became reclaimable") — a transient remote wedge became
//! total-kernel loss. Fix: `map_page` returns `Result<(), MapError>`;
//! on shootdown failure it rolls the leaf back (`unmap_page_no_flush`)
//! and returns `MapError::ShootdownFailed`. Because a remote CPU may
//! still hold a stale translation, the R0.1D contract forbids
//! reclaiming the frame on that path — the syscall arms retain it
//! (bounded leak), never free it.
//!
//! Production page-table derefs and the TLB coordinator are not
//! compiled on host. These tests mirror the install→fail→rollback
//! sequence on the harness TRANSLATIONS model and pin the production
//! wiring by source so the mirrors cannot drift. Software-model
//! evidence only — no hardware claim.

#[cfg(test)]
mod tests {
    use crate::mm::address::{PhysAddr, VirtAddr};
    use crate::mm::pmm::PMM;
    use crate::mm::vmm::{PageTableManager, UnmapError};

    use crate::test_sync::SHARED_STATE as TEST_LOCK;

    const VSPACE: u64 = 0x0320_0000;
    const VA: u64 = 0x0000_0000_000A_0000;

    fn read_src(rel: &str) -> String {
        std::fs::read_to_string(format!(
            "{}/../../../{}",
            env!("CARGO_MANIFEST_DIR"),
            rel
        ))
        .unwrap_or_else(|e| panic!("read {rel}: {e}"))
        .replace("\r\n", "\n")
    }

    /// Mirror of the production refusal sequence: install leaf -> flush
    /// fails -> `unmap_page_no_flush` rollback -> typed Err, frame
    /// retained. Asserts the end state the contract promises: nothing
    /// left in the tables, nothing freed.
    #[test]
    fn shootdown_failed_map_rolls_back_and_retains_frame() {
        let _guard = TEST_LOCK.lock().unwrap();
        let _ = PMM.lock().take_free_log();
        let mut vmm = PageTableManager::new_for_process(PhysAddr::new(VSPACE));
        let frame = PhysAddr::new(0x20_0000);

        vmm.map_page(VirtAddr::new(VA), frame);
        assert!(vmm.translate(VirtAddr::new(VA)).is_some(), "leaf installed");

        // The flush "fails": production calls unmap_page_no_flush here.
        let rolled = vmm.unmap_page(VirtAddr::new(VA));
        assert!(
            !matches!(rolled, Err(UnmapError::NotMapped)),
            "rollback must find the just-installed leaf"
        );
        assert!(
            vmm.translate(VirtAddr::new(VA)).is_none(),
            "after a refused map nothing is left in the tables"
        );

        // Frame retained, never freed — the ShootdownFailed contract.
        assert!(
            PMM.lock()
                .free_log()
                .iter()
                .all(|(a, _, _)| a.as_u64() != frame.as_u64()),
            "a shootdown-refused frame must be retained, never freed"
        );
    }

    /// A refused map on one VSpace must not disturb a sibling VSpace's
    /// translation of the same VA (tables are keyed by root).
    #[test]
    fn rollback_is_scoped_to_the_edited_vspace() {
        let _guard = TEST_LOCK.lock().unwrap();
        let mut a = PageTableManager::new_for_process(PhysAddr::new(VSPACE));
        let mut b = PageTableManager::new_for_process(PhysAddr::new(VSPACE + 0x1000));
        let frame = PhysAddr::new(0x21_0000);
        b.map_page(VirtAddr::new(VA), frame);

        a.map_page(VirtAddr::new(VA), PhysAddr::new(0x22_0000));
        let _ = a.unmap_page(VirtAddr::new(VA));

        assert!(a.translate(VirtAddr::new(VA)).is_none());
        assert_eq!(
            b.translate(VirtAddr::new(VA)).map(|p| p.as_u64()),
            Some(frame.as_u64()),
            "rollback cleared a different VSpace's leaf"
        );
    }

    /// Mutation criterion: revert `map_page` to `Result<(), &'static str>`,
    /// restore the panic, or drop the rollback and these assertions fail.
    #[test]
    fn map_page_typed_refusal_pinned_by_source() {
        let src = read_src("kernel/src/mm/vmm.rs");

        assert!(
            src.contains("pub enum MapError"),
            "MapError type must exist"
        );
        assert!(
            src.contains("Refused(&'static str)")
                && src.contains("ShootdownFailed(crate::mm::tlb::TlbShootdownError)"),
            "MapError needs the Refused + ShootdownFailed variants"
        );
        assert!(
            src.contains("pub fn map_page(&mut self, virt: VirtAddr, phys: PhysAddr, flags: PageFlags) -> Result<(), MapError>"),
            "map_page must return Result<(), MapError>"
        );
        assert!(
            !src.contains("map shootdown failed before mapping became reclaimable"),
            "the post-map shootdown panic must be gone"
        );

        // On flush failure: leaf rollback precedes the typed error.
        let flush = src
            .find("if let Err(error) = super::tlb::flush_vspace_invalidations_batched")
            .expect("map_page must inspect the flush result");
        let rollback = src[flush..]
            .find("unmap_page_no_flush(virt)")
            .expect("shootdown failure must roll the leaf back");
        let err = src[flush..]
            .find("Err(MapError::ShootdownFailed(error))")
            .expect("typed ShootdownFailed return");
        assert!(rollback < err, "rollback precedes the Err return");

        // W^X invariant panic retained (kernel-contract, not ring-3
        // reachable — every user flag source is pre-gated).
        assert!(
            src.contains("W^X violation"),
            "the W^X kernel-contract panic must remain"
        );
    }

    /// The five ring-3-facing map verbs must translate the shootdown
    /// variant into a typed refusal — and the two arms whose frames are
    /// kernel-side allocations (stack page, anon page) must retain, not
    /// free, on ShootdownFailed.
    #[test]
    fn syscall_map_verbs_handle_shootdown_refusal_pinned_by_source() {
        let src = read_src("kernel/src/syscall/mod.rs");

        let sites = src.matches("MapError::ShootdownFailed").count();
        assert!(
            sites >= 5,
            "expected ShootdownFailed handling at >=5 map verbs, found {sites}"
        );

        // SYS_VSPACE_MAP_ANON: refused frame retained, prefix rolled back.
        let anon = src.find("SYS_VSPACE_MAP_ANON").expect("anon arm");
        let anon_shoot = src[anon..]
            .find("SYS_VSPACE_MAP_ANON: TLB shootdown failed")
            .map(|i| anon + i)
            .expect("anon arm logs the shootdown refusal");
        let anon_tail = &src[anon_shoot..anon_shoot + 1500.min(src.len() - anon_shoot)];
        assert!(
            anon_tail.contains("retained"),
            "anon arm must mark the refused frame retained"
        );
        assert!(
            !anon_tail[..anon_tail.find("return u64::MAX").unwrap_or(anon_tail.len())]
                .contains("PMM.lock().free(phys"),
            "anon arm must NOT free the refused frame"
        );
        assert!(
            anon_tail.contains("rollback_anon_user_pages"),
            "anon arm still rolls the mapped prefix back"
        );

        // SYS_TCB_CONFIGURE auto-stack: refused frame not reclaimed.
        let stack = src
            .find("stack map shootdown failed")
            .expect("stack arm logs the shootdown refusal");
        let stack_tail = &src[stack..stack + 900.min(src.len() - stack)];
        assert!(
            stack_tail.contains("NOT reclaimed"),
            "stack arm documents the retained frame"
        );
        assert!(
            stack_tail.contains("unpin_vspace_walk"),
            "stack arm releases the walk pin before refusing"
        );

        // FRAME_MAP + VSPACE_MAP_FRAME: rolled back, typed reason.
        assert_eq!(
            src.matches("TLB shootdown failed; mapping rolled back").count(),
            2,
            "FRAME_MAP and VSPACE_MAP_FRAME refuse with rollback"
        );
        // FRAME_PROTECT re-map: page left unmapped like the unmap arm.
        assert!(
            src.contains("SYS_FRAME_PROTECT: TLB shootdown failed"),
            "FRAME_PROTECT re-map arm handles the refusal"
        );
    }

    /// The `create_user_thread` slot `expect` is a BOOT-ONLY invariant:
    /// its only callers are the init loader and the embedded-manifest
    /// spawn pipeline — the ring-3-reachable path (`SYS_TCB_CREATE`)
    /// already refuses typed via `create_managed_user_thread`.
    #[test]
    fn create_user_thread_pool_expect_is_boot_only_pinned_by_source() {
        let sched = read_src("kernel/src/sched/scheduler.rs");
        let doc = sched
            .find("LANE-09 invariant pin")
            .expect("create_user_thread documents the invariant");
        let expect = sched
            .find("alloc_slot().expect")
            .expect("slot expect site");
        assert!(
            doc < expect,
            "the invariant pin must sit above the expect"
        );

        // The managed (ring-3) path refuses typed.
        let managed = sched
            .find("fn create_managed_user_thread")
            .expect("managed thread path");
        let managed_body = &sched[managed..managed + 4000.min(sched.len() - managed)];
        assert!(
            managed_body.contains("no free thread slots"),
            "SYS_TCB_CREATE path must refuse typed on pool exhaustion"
        );

        // The syscall table routes SYS_TCB_CREATE to the managed path.
        let sysc = read_src("kernel/src/syscall/mod.rs");
        let tcb_create = sysc
            .find("SYS_TCB_CREATE")
            .expect("SYS_TCB_CREATE arm");
        let tcb_body = &sysc[tcb_create..tcb_create + 3000.min(sysc.len() - tcb_create)];
        assert!(
            tcb_body.contains("create_managed_user_thread"),
            "SYS_TCB_CREATE must use the refusing path"
        );

        // No syscall arm calls the boot-only create_user_thread.
        assert!(
            !sysc.contains("create_user_thread("),
            "no syscall arm may call the boot-only entry"
        );
    }

    /// QEMU-probe wiring: feature name, withhold arm widened to the probe
    /// feature, probe function, and the main.rs hook after SMP bring-up.
    #[test]
    fn lane09_probe_wiring_pinned_by_source() {
        let cargo = read_src("kernel/Cargo.toml");
        assert!(
            cargo.contains("lane09-map-shootdown-probe = []"),
            "probe feature registered"
        );

        let tlb = read_src("kernel/src/mm/tlb.rs");
        assert!(
            tlb.contains(
                "any(feature = \"r01d-tlb-ack-timeout\", feature = \"lane09-map-shootdown-probe\")"
            ),
            "withhold arm widened to the probe feature"
        );
        assert!(
            tlb.contains("pub fn run_lane09_map_shootdown_probe"),
            "probe function exists"
        );
        assert!(
            tlb.contains("[LANE09] map-shootdown: verdict=PASS"),
            "probe emits the PASS marker"
        );

        let main = read_src("kernel/src/main.rs");
        assert!(
            main.contains("run_lane09_map_shootdown_probe()"),
            "main.rs invokes the probe"
        );
    }
}
