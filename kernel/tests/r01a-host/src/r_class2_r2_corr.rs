//! Lane `corr/class-2-r2` (r_class2_r2_corr): the second-round
//! corrective for `docs/reviews/REVIEW-CLASS2-CORR.md`'s
//! R-CLASS2-CORR-1-1..4 (`rev/class-2-corr`, REVISE 0c/0M/2m/2n).
//! Report `docs/corr/CLASS2-R2-CORRECTIVE.md`; commit
//! `class2-r2-corr: ×N`.
//!
//! R-1: `quiesce_msi_route` writes the IRTE present-bit INSIDE the
//!      `SMOKE_MANAGER` try-lock closure with the owner verdict — the
//!      guard is live at the write (no guard-drop→write window);
//!      pinned mechanically here and in `r_class2_corr_rev1`'s
//!      re-aimed pins.
//! R-2: the dead-notification ISR sweep parks each evicted route on
//!      the bounded `ORPHANED_MSI_ROUTES` queue (capacity = the
//!      registry's 16 — an entry orphans at most once, so overflow is
//!      impossible); both release paths (`unbind_irq_lines_for_claim`,
//!      `reap_dead_bound_interrupts`) drain it — band slot + authored
//!      IRTE + reserved vector return to circulation, and a
//!      try-lock-failed quiesce is superseded by the drain's
//!      `unprogram_msi_irte` P-clear (never left present forever).
//!      The churn test drives 80 cycles (>16 vector slots, >64 IRTE
//!      slots) and asserts the pools return to full each pass.
//! R-3: `docs/a-class2-corr.md` erratum line reconciles the `×7`
//!      header with the landed `corr class-2: ×1` commit title.
//! R-4: `IrteBand::alloc_stamped` refuses at the `u64::MAX` ceiling
//!      (honest exhaustion — saturation would alias live tags) and
//!      the field doc says saturates, not wraps.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, RootCspaceProfile, CLAIM_TEST_DEVICE_TREE};
    use crate::iommu::{IommuBackendKind, IommuUnit};
    use crate::mm::address::PhysAddr;
    use crate::pci::device::Bdf;
    use crate::pci::ecam;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::device_tree::{
        DeviceId, DeviceTree, DeviceType, IommuIrState, PciMsiCapabilityEvidence, PlatformDevice,
    };
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::platform::ownership::{self, ClaimRecordState};
    use crate::source_pins::read_anchor;
    use crate::syscall::{MsiRoute, BOUND_INTERRUPTS, MSI_VECTOR_BASE, MSI_VECTOR_TOP};
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    // ── fixtures (the r36_3 claim convention, trimmed) ────────────

    const MSI_BDF: (u8, u8, u8) = (0, 5, 0);
    const BASE_SLOT: u64 = 10;
    const NOTIF_SLOT: u64 = 40;
    const OUT_SLOT: u64 = 44;
    const ANCHOR_SLOT: u64 = 60;
    const TARGET_CPTR: u64 = 70;
    const HANDLE_BARE: u64 = 0;

    const REPORT_MD: &str = "docs/corr/CLASS2-R2-CORRECTIVE.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/class2-r2-corr.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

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

    /// A covering Intel unit — `ir_on` the §5.4 arming, `band` the
    /// door-visible `[base, entries)` tail.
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

    /// Re-aim (r01a-candidatos): the MSI-bind vector-count gate added by
    /// 4d0bd03ab (F-PCI, 2026-10-09) reads the function's declared MSI /
    /// MSI-X count through the ECAM door; without a seeded MCFG + shadow
    /// every bind earned Invalid("MSI table index exceeds ...") — same
    /// fixture seeding as r36_3 (f1664e260). MSI-X table size 0x7F -> 128 vectors (the churn pin binds table_index 0..79).
    const ECAM_BASE: u64 = 0xE000_0000;

    fn ecam_phys((_bus, device, function): (u8, u8, u8), offset: u16) -> u64 {
        ECAM_BASE + ((device as u64) << 15) + ((function as u64) << 12) + offset as u64
    }

    fn seed_shadow(phys: u64, value: u32) {
        let mut shadow = ecam::ECAM_TEST_SHADOW.lock();
        if let Some(entry) = shadow.iter_mut().find(|e| e.0 == phys) {
            entry.1 = value;
        } else {
            shadow.push((phys, value)).expect("shadow slot");
        }
    }

    fn install_door_mcfg() {
        let mut entries = heapless::Vec::new();
        entries
            .push(crate::acpi::mcfg::McfgEntry {
                base_address: ECAM_BASE,
                segment_group: 0,
                start_bus: 0,
                end_bus: 0xff,
            })
            .expect("one mcfg entry");
        ecam::install_door_mcfg(&crate::acpi::mcfg::McfgTable { entries });
    }

    /// The shared-state surface a pin mutates — reset on entry and
    /// exit. The R-2 queue is cleared alongside the registry/vector/
    /// band surfaces so parked routes never leak across tests.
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
            install_door_mcfg();
            ecam::ECAM_TEST_SHADOW.lock().clear();
            seed_shadow(ecam_phys(MSI_BDF, 0x50), 5 << 17);
            seed_shadow(ecam_phys(MSI_BDF, 0xB0), 0x7F << 16);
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
            ecam::ECAM_TEST_SHADOW.lock().clear();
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

    /// The ISR sweep's evict-then-park shape, driven on host (the
    /// sweep itself lives in `kernel/src/syscall/mod.rs`, which the
    /// host crate does not mount): pop the registry entry for
    /// `vector`, hand its route to `orphan_msi_route` — exactly the
    /// production order (evict under `BOUND_INTERRUPTS`, drop the
    /// guard, park bare).
    fn sweep_evict_and_park(vector: u16) -> MsiRoute {
        let route = {
            let mut registry = BOUND_INTERRUPTS.lock();
            let pos = registry
                .iter()
                .position(|s| matches!(s, Some(b) if b.irq == vector))
                .expect("binding registered");
            registry[pos].take().unwrap().msi.unwrap()
        };
        crate::syscall::orphan_msi_route(route);
        route
    }

    // ── R-2 behavioral pins ───────────────────────────────────────

    /// The deferred-release queue is bounded and leak-free under
    /// repeated deaths: 80 bind → sweep-evict → park → drain cycles —
    /// more than the 16-vector band and the 64-slot IRTE band — must
    /// return the pools to full every pass (a leak would exhaust them
    /// before 80), and each re-mint lands the same top-down indices.
    #[test]
    fn r2_orphan_churn_leak_free() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _f = MsiFixture::setup();
        let (mut space, _root, caller_cap, target, target_handle) = claim_space();
        let _claim_gen = claim(&mut space, &caller_cap, MSI_BDF, BASE_SLOT, ANCHOR_SLOT);
        install_notification(&mut space, target, NOTIF_SLOT as usize);
        install_covering_unit(true, true, 0xC0, 0x100, false);

        for i in 0..80u64 {
            let outcome = bind(
                &mut space,
                target_handle,
                BASE_SLOT + HANDLE_BARE,
                NOTIF_SLOT,
                OUT_SLOT + i,
                i,
            );
            // A leak-free pool re-mints the same indices every cycle.
            assert_eq!(outcome.vector, MSI_VECTOR_BASE);
            assert_eq!(outcome.irte_index, 0xFF);

            sweep_evict_and_park(outcome.vector);
            // Parked ≠ released: the vector stays allocated until a
            // drain consumes the queue.
            assert_eq!(crate::syscall::orphaned_msi_route_count(), 1);
            assert_eq!(crate::syscall::msi_vector_allocated_count(), 1);

            crate::syscall::drain_orphaned_msi_routes();
            assert_eq!(crate::syscall::orphaned_msi_route_count(), 0);
            assert_eq!(crate::syscall::msi_vector_allocated_count(), 0);
            assert!(BOUND_INTERRUPTS.lock().iter().all(Option::is_none));
        }
    }

    /// Both release paths consume the queue — `unbind_irq_lines_for_claim`.
    #[test]
    fn r2_unbind_drains_orphans() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _f = MsiFixture::setup();
        let (mut space, _root, caller_cap, target, target_handle) = claim_space();
        let claim_gen = claim(&mut space, &caller_cap, MSI_BDF, BASE_SLOT, ANCHOR_SLOT);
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
        sweep_evict_and_park(outcome.vector);
        assert_eq!(crate::syscall::orphaned_msi_route_count(), 1);
        assert_eq!(crate::syscall::msi_vector_allocated_count(), 1);

        // Claim teardown drains the parked route even though no
        // registry entry remains for it.
        let evicted = crate::syscall::unbind_irq_lines_for_claim(dev(MSI_BDF), claim_gen);
        assert!(evicted.is_empty(), "the swept entry was already evicted");
        assert_eq!(crate::syscall::orphaned_msi_route_count(), 0);
        assert_eq!(crate::syscall::msi_vector_allocated_count(), 0);
    }

    /// Both release paths consume the queue — `reap_dead_bound_interrupts`
    /// drains an orphan while reaping an unrelated dead binding.
    #[test]
    fn r2_reap_drains_orphans() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _f = MsiFixture::setup();
        let (mut space, _root, caller_cap, target, target_handle) = claim_space();
        let _claim_gen = claim(&mut space, &caller_cap, MSI_BDF, BASE_SLOT, ANCHOR_SLOT);
        install_notification(&mut space, target, NOTIF_SLOT as usize);
        install_notification(&mut space, target, (NOTIF_SLOT + 1) as usize);
        install_covering_unit(true, true, 0xC0, 0x100, false);

        // First binding: sweep-evicted and parked — vector parked.
        let first = bind(
            &mut space,
            target_handle,
            BASE_SLOT + HANDLE_BARE,
            NOTIF_SLOT,
            OUT_SLOT,
            0,
        );
        sweep_evict_and_park(first.vector);
        assert_eq!(crate::syscall::orphaned_msi_route_count(), 1);
        assert_eq!(crate::syscall::msi_vector_allocated_count(), 1);

        // Second binding on a fresh notification; kill the notif so
        // the syscall-side reaper owns its release.
        let second = bind(
            &mut space,
            target_handle,
            BASE_SLOT + HANDLE_BARE,
            NOTIF_SLOT + 1,
            OUT_SLOT + 1,
            1,
        );
        {
            let notif = space
                .test_slot_cap(target, (NOTIF_SLOT + 1) as usize)
                .expect("notification cap");
            CDT.lock().revoke(notif.cdt_node);
        }
        let evicted = crate::syscall::reap_dead_bound_interrupts();
        assert_eq!(evicted.as_slice(), &[second.vector]);
        // The dead binding's own release ran in-hold; the drain then
        // freed the parked route — nothing leaks.
        assert_eq!(crate::syscall::orphaned_msi_route_count(), 0);
        assert_eq!(crate::syscall::msi_vector_allocated_count(), 0);
        assert!(BOUND_INTERRUPTS.lock().iter().all(Option::is_none));
    }

    // ── shape pins ────────────────────────────────────────────────

    /// R-1 complement: SMOKE_MANAGER stays a leaf — the guarded
    /// closure that owns the verdict + write takes no lock (no
    /// `.lock(` between `.map(|manager|` and `.unwrap_or`), and the
    /// write sits inside it.
    #[test]
    fn r1_guarded_closure_is_leaf_and_holds_the_write() {
        let io = read_anchor("kernel/src/iommu/mod.rs");
        let body = &io[io.find("pub fn quiesce_msi_route(").unwrap()..];
        let body = &body[..body.find("\n}\n").unwrap_or(body.len())];
        let map = body.find(".map(|manager|").unwrap();
        let close = body.find(".unwrap_or(false)").unwrap();
        let closure = &body[map..close];
        assert!(
            !closure.contains(".lock("),
            "the SMOKE_MANAGER closure takes a lock — leaf broken"
        );
        assert!(
            closure.contains("write_volatile"),
            "the IRTE write escaped the guarded closure"
        );
        assert!(closure.contains("is_allocated(route.irte_index)"));
    }

    /// R-2 complement: the sweep parks BEFORE the best-effort quiesce
    /// — a try-lock-failed quiesce can never be the route's last word
    /// (the drain's `unprogram_msi_irte` clears P under SMOKE_MANAGER).
    #[test]
    fn r2_sweep_parks_before_quiesce() {
        // Re-aim (corr-exp-irq): F-EXPIRQ-REV-3 deferred the sweep leg
        // to `drain_pending_irq_deliveries` in abi.rs.
        let s = read_anchor("kernel/src/syscall/abi.rs");
        let body = &s[s.find("fn drain_pending_irq_deliveries(").unwrap()..];
        let body = &body[..body.find("\n}\n").unwrap_or(body.len())];
        let park = body.find("orphan_msi_route(route)").unwrap();
        let quiesce = body.find("quiesce_msi_route(&route)").unwrap();
        assert!(
            park < quiesce,
            "quiesce ahead of park — the queue must see the route first"
        );
        // Re-aim (class2-r3-corr): the queue's capacity is now derived
        // from the registry's bound by const — the depth ≥ slots
        // invariant is structural, not a pair of literals.
        let ab = read_anchor("kernel/src/syscall/abi.rs");
        assert!(ab.contains("Mutex<heapless::Vec<MsiRoute, ORPHANED_MSI_ROUTES_MAX>>"));
        assert!(ab.contains("Mutex<[Option<BoundInterrupt>; BOUND_INTERRUPTS_MAX]>"));
    }

    /// R-4 complement: `IrteBand` refuses at the generation ceiling —
    /// pinned behaviorally on a stub band is impossible (2^64 mints
    /// unreachable), so the refuse arm is pinned at the source.
    #[test]
    fn r4_refuse_at_generation_ceiling() {
        let ir = read_anchor("kernel/src/iommu/intel_ir.rs");
        let alloc = &ir[ir.find("pub fn alloc_stamped(").unwrap()..];
        let alloc = &alloc[..alloc.find("\n    }\n").unwrap_or(alloc.len())];
        let refuse = alloc.find("if self.stamp_seq == u64::MAX {").unwrap();
        let alloc_bit = alloc
            .find("let bit = 63 - self.free_map.leading_zeros();")
            .unwrap();
        assert!(
            refuse < alloc_bit,
            "the refuse arm must run before the free-map bit clears"
        );
    }

    /// Deliverables: the report, ledger row at END (or admitted), the
    /// sidecar tails, this mod declared once at END (or admitted).
    #[test]
    fn deliverables_pinned() {
        let r = read_anchor(REPORT_MD);
        for n in [
            "CLASS2-R2-CORRECTIVE",
            "class2-r2-corr",
            "R-CLASS2-CORR-1-1",
            "R-CLASS2-CORR-1-2",
            "R-CLASS2-CORR-1-3",
            "R-CLASS2-CORR-1-4",
            "ORPHANED_MSI_ROUTES",
        ] {
            assert!(r.contains(n), "corrective report missing `{n}`");
        }
        let t = read_anchor(TRACK_U);
        let led = &t[t.find("## U-ledger").unwrap()..];
        let last = led.lines().filter(|l| l.starts_with('|')).last().unwrap();
        assert!(
            last.starts_with("| class2-r2-corr |") || crate::successor_admits(last.trim()),
            "class2-r2-corr row not last"
        );
        assert_eq!(t.matches("| class2-r2-corr |").count(), 1);
        let sc = read_anchor(SIDECAR);
        for n in [
            "test result: ok.",
            "PASS: frozen surface identical",
            "Finished `dev` profile",
        ] {
            assert!(sc.contains(n), "sidecar missing `{n}`");
        }
        let lib = read_anchor(LIB_RS);
        assert_eq!(lib.matches("pub mod r_class2_r2_corr;").count(), 1);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_class2_r2_corr;" || crate::successor_admits(last_mod),
            "r_class2_r2_corr mod not last"
        );
    }
}
