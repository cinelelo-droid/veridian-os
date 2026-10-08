//! Lane `corr/class-2-r3` (r_class2_r3_corr): the third-round
//! corrective for `docs/reviews/REVIEW-CLASS2-R2.md`'s
//! R-CLASS2-R2-1-1..4 (`rev/class-2-r2`, REVISE 0c/1M/0m/3n).
//! Report `docs/corr/CLASS2-R3-CORRECTIVE.md`; commit
//! `class2-r3-corr: ×N`.
//!
//! R-1 (M): the dead-notification ISR sweep parks `bound.msi` ONLY
//!      when its `same_entry` evict actually matched (`evicted`
//!      recorded under the registry hold) — a stale clone parked
//!      after a cross-CPU release+rebind can no longer be queued —
//!      AND `release_msi_route` re-checks the band slot's owner tag
//!      under SMOKE_MANAGER, returning a verdict that gates the
//!      vector free, so a stale parked route frees neither (the
//!      re-minted binding owns all three). Both mechanisms pinned at
//!      the production text and driven behaviorally by the
//!      race-model test below.
//! R-2 (n): the queue bound is structural — capacity derives from
//!      `BOUND_INTERRUPTS_MAX` with a const assert — and the
//!      unreachable push-fail arm counts + reports the leak via
//!      `ORPHANED_MSI_ROUTES_DROPPED`, never `let _`.
//! R-3 (n): the syscall-side take of `ORPHANED_MSI_ROUTES` runs inside
//!      `without_interrupts` (the `IOAPIC_LOCK` precedent) — the
//!      same-CPU ISR↔syscall deadlock edge is removed; documented on
//!      the static.
//! R-4 (n): park-on-evict is pinned to the production source text
//!      (`if evicted` orders before `orphan_msi_route`) and the race
//!      is modeled on host: unbind+rebind in the clone→evict window →
//!      the stale route is discarded, the live IRTE slot and vector
//!      untouched.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, RootCspaceProfile, CLAIM_TEST_DEVICE_TREE};
    use crate::iommu::{IommuBackendKind, IommuUnit};
    use crate::mm::address::PhysAddr;
    use crate::pci::device::Bdf;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::device_tree::{
        DeviceId, DeviceTree, DeviceType, IommuIrState, PciMsiCapabilityEvidence, PlatformDevice,
    };
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::platform::ownership::{self, ClaimRecordState};
    use crate::source_pins::read_anchor;
    use crate::syscall::{
        BoundInterrupt, MsiRoute, BOUND_INTERRUPTS, MSI_VECTOR_BASE, MSI_VECTOR_TOP,
    };
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    // ── fixtures (the r_class2_r2_corr convention) ────────────────

    const MSI_BDF: (u8, u8, u8) = (0, 5, 0);
    const BASE_SLOT: u64 = 10;
    const NOTIF_SLOT: u64 = 40;
    const OUT_SLOT: u64 = 44;
    const ANCHOR_SLOT: u64 = 60;
    const TARGET_CPTR: u64 = 70;
    const HANDLE_BARE: u64 = 0;

    const REPORT_MD: &str = "docs/corr/CLASS2-R3-CORRECTIVE.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/class2-r3-corr.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const IOMMU: &str = "kernel/src/iommu/mod.rs";

    fn pci_bdf((bus, device, function): (u8, u8, u8)) -> PciBdf {
        PciBdf::new(0, bus, device, function).expect("pci bdf")
    }

    fn kernel_bdf((bus, device, function): (u8, u8, u8)) -> Bdf {
        Bdf {
            segment: 0,
            bus,
            device,
            function,
        }
    }

    fn dev(bdf: (u8, u8, u8)) -> DeviceId {
        DeviceId::Pci(pci_bdf(bdf))
    }

    fn claim_target(bdf: (u8, u8, u8)) -> u64 {
        ((bdf.0 as u64) << 16) | ((bdf.1 as u64) << 11) | ((bdf.2 as u64) << 8)
    }

    const MSI_EVIDENCE: PciMsiCapabilityEvidence = PciMsiCapabilityEvidence {
        msi_offset: Some(0x50),
        msix_offset: Some(0xB0),
        list_malformed: false,
    };

    fn msi_tree() -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        tree.register_device(
            PlatformDevice::new(
                dev(MSI_BDF),
                DeviceType::Generic(0),
                DeviceCapabilities::from_bits(0),
                InterruptSource::PciMsiX {
                    bdf: pci_bdf(MSI_BDF),
                    table_entry: 0,
                },
            )
            .try_with_msi_capability(MSI_EVIDENCE)
            .unwrap(),
        )
        .unwrap();
        Box::leak(Box::new(tree))
    }

    fn install_covering_unit(
        ir_on: bool,
        table_installed: bool,
        band_base: u32,
        band_entries: u32,
        include_all: bool,
    ) {
        crate::iommu::test_reset_iommu_manager();
        let mut unit = IommuUnit::new(IommuBackendKind::IntelVtd, 0, 0xFED9_0000, include_all);
        unit.add_scope_device(kernel_bdf(MSI_BDF));
        if ir_on {
            unit.ir = IommuIrState::enabled(&[0x28, 0x30, 0x38, 0x40]).expect("ir state");
        }
        if table_installed {
            unit.tables.intel_ir = Some(crate::iommu::tables::IntelIrTable {
                base: PhysAddr::new(0xDEAD_0000),
                size_sel: 7,
            });
        }
        unit.irte_band = crate::iommu::intel_ir::IrteBand::new(band_base, band_entries);
        crate::iommu::test_install_iommu_unit(unit);
    }

    struct MsiFixture;
    impl MsiFixture {
        fn setup() -> Self {
            ownership::reset_ownership();
            *CLAIM_TEST_DEVICE_TREE.lock() = Some(msi_tree());
            *BOUND_INTERRUPTS.lock() = [const { None }; 16];
            crate::syscall::ORPHANED_MSI_ROUTES.lock().clear();
            for vector in MSI_VECTOR_BASE..MSI_VECTOR_TOP {
                crate::syscall::msi_vector_free(vector);
            }
            crate::iommu::test_reset_iommu_manager();
            CDT.lock().init(2048);
            MsiFixture
        }
    }
    impl Drop for MsiFixture {
        fn drop(&mut self) {
            ownership::reset_ownership();
            *CLAIM_TEST_DEVICE_TREE.lock() = None;
            *BOUND_INTERRUPTS.lock() = [const { None }; 16];
            crate::syscall::ORPHANED_MSI_ROUTES.lock().clear();
            for vector in MSI_VECTOR_BASE..MSI_VECTOR_TOP {
                crate::syscall::msi_vector_free(vector);
            }
            crate::iommu::test_reset_iommu_manager();
        }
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

    fn claim_space() -> (Box<CapabilitySpace>, u64, Capability, u64, ObjectHandle) {
        setup_usable_ram();
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(8).expect("root CNode");
        let root_handle = space
            .test_handle_for(CapType::CNode, root)
            .expect("root handle");
        space
            .register_root_profile(root_handle, RootCspaceProfile::SystemManager)
            .expect("profile registers");
        let caller_cap = Capability::for_object(CapType::CNode, CapRights::ALL, root_handle);
        space
            .test_insert_cap(root, 0, caller_cap.clone())
            .expect("root self cap");
        let target = space.test_create_cnode(8).expect("target CNode");
        let target_handle = space
            .test_handle_for(CapType::CNode, target)
            .expect("target handle");
        space
            .register_root_profile(target_handle, RootCspaceProfile::Minimal)
            .expect("target profile");
        space
            .test_insert_cap(
                root,
                TARGET_CPTR as usize,
                Capability::for_object(CapType::CNode, CapRights::ALL, target_handle),
            )
            .expect("target cap in caller root");
        (space, root, caller_cap, target, target_handle)
    }

    fn claim(
        space: &mut CapabilitySpace,
        caller_cap: &Capability,
        bdf: (u8, u8, u8),
        base_slot: u64,
        anchor_slot: u64,
    ) -> u32 {
        let claim_gen = space
            .device_claim(
                caller_cap,
                claim_target(bdf),
                TARGET_CPTR,
                base_slot,
                0,
                anchor_slot,
            )
            .expect("claim succeeds");
        assert_eq!(
            ownership::claim_state(&dev(bdf)),
            Some(ClaimRecordState::Live),
            "claim must publish a live record"
        );
        claim_gen
    }

    fn install_notification(space: &mut CapabilitySpace, root: u64, slot: usize) {
        space
            .test_create_notification(root, slot)
            .expect("notification install");
    }

    fn bind(
        space: &mut CapabilitySpace,
        target_handle: ObjectHandle,
        handle_slot: u64,
        notif_slot: u64,
        out_slot: u64,
        table_index: u64,
    ) -> crate::cap::space::MsiBindOutcome {
        space
            .interrupt_msi_bind(
                target_handle,
                handle_slot,
                table_index,
                notif_slot,
                0xABCD,
                out_slot,
            )
            .expect("bind mints")
    }

    /// The ISR's clone: the `BoundInterrupt` a `trigger_hardware_interrupt`
    /// sweep would carry — read from the registry before the window.
    fn clone_bound(vector: u16) -> BoundInterrupt {
        BOUND_INTERRUPTS
            .lock()
            .iter()
            .flatten()
            .find(|b| b.irq == vector)
            .expect("binding registered")
            .clone()
    }

    /// The class2-r3 sweep shape, driven on host: evict under the
    /// registry hold, record `evicted`, drop the guard, park ONLY on
    /// the verdict — the production order at syscall/mod.rs's
    /// dead-notification arm. Returns `evicted`.
    fn sweep_evict_and_park(bound: &BoundInterrupt) -> bool {
        let mut evicted = false;
        {
            let mut registry = BOUND_INTERRUPTS.lock();
            for slot in registry.iter_mut() {
                let same_entry = slot.as_ref().map_or(false, |entry| {
                    entry.irq == bound.irq
                        && entry.notification.cdt_node == bound.notification.cdt_node
                        && entry.notification.cdt_gen == bound.notification.cdt_gen
                        && entry.msi == bound.msi
                });
                if same_entry {
                    *slot = None;
                    evicted = true;
                }
            }
        }
        if evicted {
            if let Some(route) = bound.msi {
                crate::syscall::orphan_msi_route(route);
            }
        }
        evicted
    }

    // ── R-1 race-model: stale park discarded, live binding intact ──

    /// R-CLASS2-R2-1-1 closed, mechanism level: bind → clone (the ISR's
    /// snapshot) → cross-CPU teardown (unbind releases slot + vector) →
    /// rebind (re-mints the SAME band slot + vector under a NEW owner
    /// tag) → the stale sweep's evict matches nothing → nothing parked.
    /// Then the defense-in-depth leg: park the stale route DIRECTLY
    /// (what the unconditional shape did) → the drain's owner check
    /// refuses it — the live binding's vector stays allocated and its
    /// band slot stays owned, so the next bind mints the NEXT slot.
    #[test]
    fn r1_stale_park_discarded_live_untouched() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _f = MsiFixture::setup();
        let (mut space, _root, caller_cap, target, target_handle) = claim_space();
        let claim_gen = claim(&mut space, &caller_cap, MSI_BDF, BASE_SLOT, ANCHOR_SLOT);
        install_notification(&mut space, target, NOTIF_SLOT as usize);
        install_covering_unit(true, true, 0xC0, 0x100, false);

        let first = bind(
            &mut space,
            target_handle,
            BASE_SLOT + HANDLE_BARE,
            NOTIF_SLOT,
            OUT_SLOT,
            0,
        );
        let stale_bound = clone_bound(first.vector);

        // The race window: a cross-CPU teardown releases the route
        // (slot freed → rebind re-mints it under the next stamp), THEN
        // the ISR's sweep runs with the stale clone.
        let evicted = crate::syscall::unbind_irq_lines_for_claim(dev(MSI_BDF), claim_gen);
        assert_eq!(evicted.as_slice(), &[first.vector]);
        assert_eq!(crate::syscall::msi_vector_allocated_count(), 0);

        let second = bind(
            &mut space,
            target_handle,
            BASE_SLOT + HANDLE_BARE,
            NOTIF_SLOT,
            OUT_SLOT + 1,
            1,
        );
        assert_eq!(second.vector, first.vector, "vector re-minted");
        assert_eq!(second.irte_index, first.irte_index, "band slot re-minted");

        // The gated sweep: same_entry matches nothing → no park.
        assert!(
            !sweep_evict_and_park(&stale_bound),
            "stale sweep must not evict"
        );
        assert_eq!(crate::syscall::orphaned_msi_route_count(), 0);

        // Defense-in-depth leg: force the stale route onto the queue —
        // the shape the pre-fix code produced unconditionally.
        crate::syscall::orphan_msi_route(stale_bound.msi.unwrap());
        crate::syscall::drain_orphaned_msi_routes();
        assert_eq!(crate::syscall::orphaned_msi_route_count(), 0);
        // The live binding is untouched: vector still allocated…
        assert_eq!(
            crate::syscall::msi_vector_allocated_count(),
            1,
            "stale drain freed the re-minted vector"
        );
        // …and the band slot stays owned — the next bind mints the NEXT
        // index (a freed live slot would re-mint the same 0xFF).
        let third = bind(
            &mut space,
            target_handle,
            BASE_SLOT + HANDLE_BARE,
            NOTIF_SLOT,
            OUT_SLOT + 2,
            2,
        );
        assert_eq!(third.vector, second.vector + 1);
        assert_eq!(
            third.irte_index,
            second.irte_index - 1,
            "live slot was clobbered by the stale drain"
        );
        {
            let registry = BOUND_INTERRUPTS.lock();
            assert!(registry.iter().flatten().any(|b| b.irq == second.vector));
            assert!(registry.iter().flatten().any(|b| b.irq == third.vector));
        }
        assert_eq!(crate::syscall::orphaned_msi_routes_dropped(), 0);
    }

    /// The gated sweep still parks on a REAL evict: the happy path is
    /// preserved — evicted route → queue → drain frees slot + vector.
    #[test]
    fn r1_real_evict_still_parks_and_drains() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _f = MsiFixture::setup();
        let (mut space, _root, caller_cap, target, target_handle) = claim_space();
        let _claim_gen = claim(&mut space, &caller_cap, MSI_BDF, BASE_SLOT, ANCHOR_SLOT);
        install_notification(&mut space, target, NOTIF_SLOT as usize);
        install_covering_unit(true, true, 0xC0, 0x100, false);

        let outcome = bind(
            &mut space,
            target_handle,
            BASE_SLOT + HANDLE_BARE,
            NOTIF_SLOT,
            OUT_SLOT,
            0,
        );
        let bound = clone_bound(outcome.vector);
        assert!(sweep_evict_and_park(&bound), "live evict must set the flag");
        assert_eq!(crate::syscall::orphaned_msi_route_count(), 1);
        assert_eq!(crate::syscall::msi_vector_allocated_count(), 1);

        crate::syscall::drain_orphaned_msi_routes();
        assert_eq!(crate::syscall::orphaned_msi_route_count(), 0);
        assert_eq!(crate::syscall::msi_vector_allocated_count(), 0);
    }

    // ── production-source pins (R-4: pinned at the text, not only
    //    the replica) ──────────────────────────────────────────────

    /// The sweep's production text: `evicted` is declared before the
    /// registry loop, set inside `same_entry`, and the park + quiesce +
    /// mask + reclaim print all live inside `if evicted`.
    #[test]
    fn r1_production_park_gated_on_evict() {
        // Re-aim (corr-exp-irq): F-EXPIRQ-REV-3 deferred the sweep leg
        // to `drain_pending_irq_deliveries` in abi.rs; the queue item is
        // `entry`, the registry slot `reg`.
        let s = read_anchor(ABI_RS);
        let body = &s[s.find("fn drain_pending_irq_deliveries(").unwrap()..];
        let body = &body[..body.find("\n}\n").unwrap_or(body.len())];
        let decl = body.find("let mut evicted = false").unwrap();
        let set = body.find("evicted = true;").unwrap();
        let same = body.find("if same_entry {").unwrap();
        assert!(decl < same && same < set, "flag order broken");
        // The evict predicate carries the route — a re-minted entry can
        // share the vector+notification signature but never the tag.
        assert!(
            body.contains("reg.msi == entry.msi"),
            "same_entry lost the route comparison"
        );
        let gate = body.find("if evicted {").unwrap();
        for inside in [
            "orphan_msi_route(route)",
            "quiesce_msi_route(&route)",
            "ioapic::mask(entry.irq)",
            "reclaimed",
        ] {
            assert!(
                body.find(inside).unwrap() > gate,
                "{inside} escaped the evicted gate"
            );
        }
    }

    /// `release_msi_route` re-checks the owner tag under SMOKE_MANAGER
    /// and reports the verdict; the drain frees the vector ONLY on
    /// `true`.
    #[test]
    fn r1_release_owner_check_and_verdict() {
        let io = read_anchor(IOMMU);
        let rel = &io[io.find("pub fn release_msi_route(&mut self").unwrap()..];
        let rel = &rel[..rel.find("\n    }\n").unwrap_or(rel.len())];
        assert!(rel.contains("-> bool"));
        let check = rel
            .find("unit.irte_band.owner(route.irte_index)\n                    != Some(route.irte_owner_tag)")
            .unwrap();
        let unprog = rel.find("unprogram_msi_irte").unwrap();
        let free = rel.find("irte_band.free(route.irte_index)").unwrap();
        assert!(
            check < unprog && unprog < free,
            "owner check must precede the frees"
        );
        assert!(rel.contains("return false"));
        // Wrapper forwards the verdict.
        assert!(io.contains("SMOKE_MANAGER.lock().release_msi_route(route)\n}"));
        // The drain gates the vector free on it.
        let ab = read_anchor(ABI_RS);
        let drain = &ab[ab.find("pub fn drain_orphaned_msi_routes(").unwrap()..];
        let drain = &drain[..drain.find("\n}\n").unwrap_or(drain.len())];
        assert!(
            drain.contains("if crate::iommu::release_msi_route(&route) {")
                && drain.contains("MSI_VECTORS.lock().free(route.vector)"),
            "drain must free the vector only on the owner verdict"
        );
    }

    /// R-2/R-3 production pins: structural bound + counted drop +
    /// interrupt-masked syscall-side take.
    #[test]
    fn r2_r3_production_shapes() {
        let ab = read_anchor(ABI_RS);
        assert!(ab.contains("const ORPHANED_MSI_ROUTES_MAX: usize = BOUND_INTERRUPTS_MAX;"));
        assert!(
            ab.contains("const _: () = assert!(ORPHANED_MSI_ROUTES_MAX >= BOUND_INTERRUPTS_MAX)")
        );
        assert!(ab.contains("ORPHANED_MSI_ROUTES_DROPPED: core::sync::atomic::AtomicU64"));
        assert!(ab.contains(".push(route).is_err()"));
        assert!(!ab.contains("let _ = ORPHANED_MSI_ROUTES.lock().push(route);"));
        let drain = &ab[ab.find("pub fn drain_orphaned_msi_routes(").unwrap()..];
        let drain = &drain[..drain.find("\n}\n").unwrap_or(drain.len())];
        assert!(drain.contains("without_interrupts"));
        let swap = drain.find("mem::swap").unwrap();
        let release = drain.find("release_msi_route").unwrap();
        assert!(swap < release, "release moved under the orphan guard");
    }

    /// Deliverables: report, ledger row at END (or admitted), sidecar,
    /// this mod declared once at lib.rs END (or admitted).
    #[test]
    fn deliverables_pinned() {
        let r = read_anchor(REPORT_MD);
        for n in [
            "CLASS2-R3-CORRECTIVE",
            "class2-r3-corr",
            "R-CLASS2-R2-1-1",
            "R-CLASS2-R2-1-2",
            "R-CLASS2-R2-1-3",
            "R-CLASS2-R2-1-4",
        ] {
            assert!(r.contains(n), "corrective report missing `{n}`");
        }
        let t = read_anchor(TRACK_U);
        let led = &t[t.find("## U-ledger").unwrap()..];
        let last = led.lines().filter(|l| l.starts_with('|')).last().unwrap();
        assert!(
            last.starts_with("| class2-r3-corr |") || crate::successor_admits(last.trim()),
            "class2-r3-corr row not last"
        );
        assert_eq!(t.matches("| class2-r3-corr |").count(), 1);
        let sc = read_anchor(SIDECAR);
        for n in [
            "test result: ok.",
            "PASS: frozen surface identical",
            "Finished `dev` profile",
        ] {
            assert!(sc.contains(n), "sidecar missing `{n}`");
        }
        let lib = read_anchor(LIB_RS);
        assert_eq!(lib.matches("pub mod r_class2_r3_corr;").count(), 1);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_class2_r3_corr;" || crate::successor_admits(last_mod),
            "r_class2_r3_corr mod not last"
        );
    }
}
