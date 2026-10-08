//! Review lane `rev-w10-ddenv-effective-scope` — hostile independent
//! review pins for lane `w10-ddenv-effective-scope` @`f6f2d72bf` (PR
//! #120 → `wave1/integration`; A-M38-2 row-13 consumption —
//! `has_dma_scope` publishes the EFFECTIVE verdict (declared ∧
//! covered) through the single-sourced
//! `platform::iommu_wiring::dma_scope_installable` the claim mint's
//! `dma_covered` now consults; review doc
//! `docs/reviews/REVIEW_W10_DDENV_EFFECTIVE_SCOPE.md`). Read-only on
//! production files and on the lane's own pins: every committed
//! claim was re-derived first-hand — the `rev_*` legs re-execute the
//! mint↔page↔DDENV agreement on an independently authored tree
//! (distinct ids — never the lane fixture's) and the equivalence
//! leg compares the predicate against the old inline mint verdict
//! lifted verbatim, cell by cell.
//!
//! Verdict SOUND — 0c/0M/0m/2n. Defect pins (`defect_*`) assert the
//! FIXED shape and are expected-red on this head:
//!
//! - F-W10D-REV-1 (n): the recount annotations misattribute the
//!   per-file split — lib.rs `recount:kernel_loc`'s comment and the
//!   sidecar's EXPECTED-RED both claim `iommu_wiring +19, space.rs
//!   +2, inventory_fill +7`; the merge-base numstat nets
//!   `+19/+1/+8` (gross 9i8d / 9i1d / 19i0d). The total +28 and the
//!   recount cell `160_265` re-measure truthful at this head (the
//!   drifting sibling pins' live left-hand sides agree); only the
//!   per-file attribution text is wrong.
//! - F-W10D-REV-2 (n): the sidecar's EXPECTED-RED enumerates the
//!   census-literal classes and the re-aimed `r_m38_2` set but never
//!   names `r_wave4_corr_rev1::m38_2_ddenv_dispositions_hold` — a
//!   semantic code-site pin freezing the deferred cell's old
//!   verbatim fill line (`...is_some()asu8`). The consumption flips
//!   it red by design; naming it matters because it is the
//!   integrator's one remaining NON-census re-aim (to the consumed
//!   fill shape), not a member of any disclosed literal class.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, RootCspaceProfile, CLAIM_TEST_DEVICE_TREE};
    use crate::ddenv;
    use crate::inventory::{InventoryPage, ResolvedClaim};
    use crate::inventory_fill::fill_inventory_page;
    use crate::mm::pmm::PMM;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::device_tree::{
        AuthorityGrantClass, AuthorityRecord, DeviceId, DeviceScope, DeviceTree, DeviceType,
        IommuUnit, IommuUnitId, PlatformDevice, DECLARED_DEVICE_NAMESPACE,
    };
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::platform::iommu_wiring::{
        dma_scope_installable, resolve_protection, DeviceProtection,
    };
    use crate::platform::ownership;
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    /// Line numbers are SOF assertions only — every pin below matches
    /// needles, never offsets.
    const IOMMU_WIRING: &str = "kernel/src/platform/iommu_wiring.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const FILL: &str = "kernel/src/loader/inventory_fill.rs";
    const DDENV: &str = "shared/src/ddenv.rs";
    const INVENTORY: &str = "shared/src/inventory.rs";
    const M38_2: &str = "kernel/tests/r01a-host/src/r_m38_2.rs";
    const WAVE4_REV1: &str = "kernel/tests/r01a-host/src/r_wave4_corr_rev1.rs";
    const AMENDMENT: &str = "docs/ring0/decisions/A-M38-2-DDENV-CORROBORATE-MINT.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LANE_DOC: &str = "docs/tracku/W10_DDENV_EFFECTIVE_SCOPE.md";
    const LANE_PINS: &str = "kernel/tests/r01a-host/src/r_w10_ddenv_effective_scope.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W10_DDENV_EFFECTIVE_SCOPE.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w10-ddenv-effective-scope.cmd.txt";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w10-ddenv-effective-scope.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn count(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    // ── The independent fixture: every verdict cell on one tree ────
    // Distinct ids from the lane's authored_tree() — the review
    // re-derives the cell truth table, it does not trust the lane
    // fixture.

    /// Covered PCI endpoint — the review unit's `Exact` scope.
    fn cov_pci() -> DeviceId {
        DeviceId::Pci(PciBdf::new(0, 0x61, 4, 0).expect("bdf"))
    }

    /// Declared-but-uncovered PCI endpoint — row 13's record class.
    fn uncov_pci() -> DeviceId {
        DeviceId::Pci(PciBdf::new(0, 0x62, 5, 0).expect("bdf"))
    }

    /// PCI id no record exists for.
    fn ghost_pci() -> DeviceId {
        DeviceId::Pci(PciBdf::new(0, 0x6f, 7, 0).expect("bdf"))
    }

    /// Platform record (namespace-1) carrying a declared scope.
    fn plat_declared() -> DeviceId {
        DeviceId::platform(DECLARED_DEVICE_NAMESPACE, 52)
    }

    /// Platform record (namespace-1) with no declared scope.
    fn plat_bare() -> DeviceId {
        DeviceId::platform(DECLARED_DEVICE_NAMESPACE, 53)
    }

    fn pci_bdf_packed(bdf: PciBdf) -> u64 {
        ((bdf.bus() as u64) << 16) | ((bdf.device() as u64) << 11) | ((bdf.function() as u64) << 8)
    }

    /// The review tree: covered PCI, uncovered PCI, declared-scope
    /// platform, scope-less platform — plus the covering unit and an
    /// authority record (the review ids never coincide with the
    /// lane's 0x50/0x51/10/11).
    fn rev_tree() -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        for (id, tag, mmio_base) in [
            (cov_pci(), 0x61u16, 0xFE91_0000u64),
            (uncov_pci(), 0x62, 0xFE92_0000),
        ] {
            let DeviceId::Pci(bdf) = id else {
                panic!("pci fixture");
            };
            let dev = PlatformDevice::new(
                id,
                DeviceType::Generic(tag),
                DeviceCapabilities::from_bits(DeviceCapabilities::DMA),
                InterruptSource::PciMsi { bdf, message: 0 },
            )
            .try_with_mmio_window(mmio_base, 0x1000)
            .expect("mmio window")
            .with_dma_scope(DeviceScope::exact(id));
            tree.register_device(dev).expect("pci endpoint registers");
        }
        for (id, tag, mmio_base, scoped, isa_line) in [
            (plat_declared(), 0x71u16, 0xFE93_0000u64, true, 9),
            (plat_bare(), 0x72, 0xFE94_0000, false, 10),
        ] {
            let DeviceId::Platform { namespace, .. } = id else {
                panic!("platform fixture");
            };
            let mut dev = PlatformDevice::new(
                id,
                DeviceType::Generic(tag),
                DeviceCapabilities::from_bits(DeviceCapabilities::DMA),
                InterruptSource::LegacyIsaLine { line: isa_line },
            )
            .try_with_mmio_window(mmio_base, 0x1000)
            .expect("mmio window");
            dev = dev
                .try_with_irq_source(InterruptSource::LegacyIsaLine { line: isa_line })
                .expect("isa line");
            if scoped {
                dev = dev.with_dma_scope(DeviceScope::platform_namespace(namespace));
            }
            tree.register_device(dev)
                .expect("platform device registers");
        }
        tree.register_iommu(IommuUnit::new(
            IommuUnitId::new(7),
            DeviceScope::exact(cov_pci()),
        ))
        .expect("covering unit registers");
        tree.register_authority_record(AuthorityRecord::new(0, AuthorityGrantClass::VmHosting))
            .expect("authority record registers");
        Box::leak(Box::new(tree))
    }

    fn rev_page() -> InventoryPage {
        let mut page = InventoryPage::new();
        fill_inventory_page(&mut page, rev_tree());
        page
    }

    /// The published record for one packed claim target.
    fn published<'p>(page: &'p InventoryPage, ns: u64, id: u64) -> &'p crate::inventory::InvDevice {
        page.devices[..page.device_count as usize]
            .iter()
            .find(|d| d.namespace as u64 == ns && d.device_id == id)
            .expect("record published")
    }

    // ── (a) The lifted-verdict equivalence ─────────────────────────

    /// The OLD inline mint verdict, lifted verbatim for comparison —
    /// the match the lane replaced by the single-sourced consult:
    /// `Pci → tree.map(resolve_protection) is Covered`,
    /// `Platform → true` unconditionally.
    fn old_inline_verdict<const N: usize>(tree: Option<&DeviceTree<N>>, id: &DeviceId) -> bool {
        match id {
            DeviceId::Pci(_) => matches!(
                tree.map(|tree| resolve_protection(tree, id)),
                Some(DeviceProtection::Covered(_))
            ),
            DeviceId::Platform { .. } => true,
        }
    }

    /// The NEW verdict exactly as the mint evaluates it.
    fn minted_verdict<const N: usize>(tree: Option<&DeviceTree<N>>, id: &DeviceId) -> bool {
        tree.map(|tree| dma_scope_installable(tree, id))
            .unwrap_or(false)
    }

    /// `dma_scope_installable` equals the lifted old verdict on every
    /// (variant × tree-state) cell REACHABLE at the mint — and the
    /// one cell where they differ `(Platform, tree=None)` is proved
    /// unreachable there by the early `Unknown` return.
    #[test]
    fn rev_lifted_verdict_equivalence() {
        let tree = rev_tree();
        // Every variant under Some(tree) — the mint's reachable
        // domain (the Device arm returns Unknown before dma_covered
        // whenever the tree is absent or the id unregistered).
        for (id, expected) in [
            (cov_pci(), true),
            (uncov_pci(), false),
            (ghost_pci(), false),
            (plat_declared(), true),
            (plat_bare(), true),
            (DeviceId::platform(0, 9), true),
        ] {
            assert_eq!(
                minted_verdict(Some(tree), &id),
                old_inline_verdict(Some(tree), &id),
                "new verdict diverges from the lifted old one: {id:?}"
            );
            assert_eq!(
                minted_verdict(Some(tree), &id),
                expected,
                "cell verdict drifted off the derived truth: {id:?}"
            );
        }
        // PCI under tree=None agrees too (both false).
        let no_tree: Option<&DeviceTree<512>> = None;
        for id in [cov_pci(), uncov_pci(), ghost_pci()] {
            assert_eq!(
                minted_verdict(no_tree, &id),
                old_inline_verdict(no_tree, &id)
            );
            assert!(!minted_verdict(no_tree, &id));
        }
        // The ONLY divergent cell: `(Platform, tree=None)` — the old
        // match returned `true` unconditionally; the new uniform
        // `unwrap_or(false)` returns `false`.
        assert!(old_inline_verdict(no_tree, &plat_declared()));
        assert!(!minted_verdict(no_tree, &plat_declared()));
        // Unreachability at the mint, anchored: the Device arm's
        // `ok_or(ClaimError::Unknown)?` on `tree.and_then(device)`
        // precedes the `let dma_covered` consult — whenever the
        // verdict runs, the tree is `Some`.
        let space = flat(&read_anchor(SPACE));
        let unknown_arm = space
            .find("ok_or(ClaimError::Unknown)?")
            .expect("the Device arm's Unknown early-return");
        let consult = space
            .find(
                "letdma_covered=tree.map(|tree|dma_scope_installable(tree,&id)).unwrap_or(false);",
            )
            .expect("the mint's predicate consult");
        assert!(
            unknown_arm < consult,
            "the Unknown early-return no longer precedes the verdict consult"
        );
    }

    /// The Platform gate is not just equivalent — it is NECESSARY:
    /// no registered unit can ever name a platform id, so gating on
    /// `resolve_protection` would deadlock every platform DMA claim.
    /// Re-executed: platform ids resolve Blocked even with a declared
    /// scope; `scope_to_platform` emits only Pci shapes.
    #[test]
    fn rev_platform_gate_necessary() {
        let tree = rev_tree();
        for id in [plat_declared(), plat_bare(), DeviceId::platform(0, 9)] {
            assert_eq!(
                resolve_protection(tree, &id),
                DeviceProtection::Blocked,
                "a unit scope resolved a platform id: {id:?}"
            );
            assert!(
                dma_scope_installable(tree, &id),
                "platform verdict must stay declaration-gated: {id:?}"
            );
        }
        // The DMAR→scope reduction constructs only PCI shapes — a
        // firmware unit's declared scope can never name a platform
        // namespace.
        let iw = flat(&read_anchor(IOMMU_WIRING));
        let scope_fn = iw
            .find("fnscope_to_platform")
            .expect("scope_to_platform exists");
        let tail = &iw[scope_fn..];
        let next_fn = tail[1..].find("fn").unwrap_or(tail.len() - 1) + 1;
        let body = &tail[..next_fn.min(tail.len())];
        assert!(
            body.contains("DeviceScope::PciBus{") && body.contains("DeviceId::Pci(bdf)"),
            "scope_to_platform no longer emits only PCI scopes"
        );
        assert!(
            !body.contains("platform_namespace"),
            "a firmware scope now names a platform namespace"
        );
    }

    // ── (b) The effective publication, recomputed ──────────────────

    /// The page's bit equals `declared ∧ installable` with BOTH
    /// conjuncts recomputed from the tree — the published value is
    /// never trusted.
    #[test]
    fn rev_page_bit_joint_recomputed() {
        let tree = rev_tree();
        let page = rev_page();
        let cov = pci_bdf_packed(match cov_pci() {
            DeviceId::Pci(bdf) => bdf,
            _ => panic!(),
        });
        let uncov = pci_bdf_packed(match uncov_pci() {
            DeviceId::Pci(bdf) => bdf,
            _ => panic!(),
        });
        for (ns, id, expect_bit) in [(0u64, cov, 1u8), (0, uncov, 0), (1, 52, 1), (1, 53, 0)] {
            let rec = published(&page, ns, id);
            let dev = tree
                .device(&match (ns, id) {
                    (0, x) => DeviceId::Pci(
                        PciBdf::new(
                            0,
                            ((x >> 16) & 0xff) as u8,
                            ((x >> 11) & 0x1f) as u8,
                            ((x >> 8) & 0x7) as u8,
                        )
                        .expect("unpack"),
                    ),
                    (n, x) => DeviceId::platform(n as u32, x),
                })
                .expect("record's device");
            let declared = dev.resources().dma_scope().is_some();
            let installable = dma_scope_installable(tree, &dev.id());
            assert_eq!(
                rec.has_dma_scope,
                (declared && installable) as u8,
                "bit != declared ∧ installable on (ns {ns}, id {id})"
            );
            assert_eq!(
                rec.has_dma_scope, expect_bit,
                "cell verdict drifted on (ns {ns}, id {id})"
            );
        }
    }

    // ── (c) Mint ↔ page ↔ DDENV agreement, re-executed ─────────────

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

    struct ClaimTablesCleanup;
    impl Drop for ClaimTablesCleanup {
        fn drop(&mut self) {
            ownership::reset_ownership();
            *CLAIM_TEST_DEVICE_TREE.lock() = None;
        }
    }

    fn packed(ns: u64, id: u64) -> u64 {
        (ns << 56) | id
    }

    fn fresh_space() -> (Box<CapabilitySpace>, u64, Capability) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        ownership::reset_ownership();
        *CLAIM_TEST_DEVICE_TREE.lock() = Some(rev_tree());
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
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
        (space, root, caller_cap)
    }

    fn add_target_root(space: &mut CapabilitySpace, caller_root: u64) -> (u64, u64) {
        let target = space.test_create_cnode(4).expect("target CNode");
        let target_handle = space
            .test_handle_for(CapType::CNode, target)
            .expect("target handle");
        space
            .register_root_profile(target_handle, RootCspaceProfile::Minimal)
            .expect("target profile registers");
        let cptr = 10;
        space
            .test_insert_cap(
                caller_root,
                cptr,
                Capability::for_object(CapType::CNode, CapRights::ALL, target_handle),
            )
            .expect("target CNode cap in caller root");
        (target, cptr as u64)
    }

    /// Covered PCI, end to end on the review fixture: the authority
    /// installs between the IoMem run and the handle; the page and
    /// the DDENV slot program describe exactly that.
    #[test]
    fn rev_covered_pci_agreement() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr) = add_target_root(&mut space, root);
        let DeviceId::Pci(bdf) = cov_pci() else {
            panic!()
        };
        let packed_id = pci_bdf_packed(bdf);
        space
            .device_claim(&caller_cap, packed(0, packed_id), cptr, 4, 0, 7)
            .expect("covered claim succeeds");

        assert_eq!(
            space.test_slot_cap(target, 4).map(|c| c.cap_type),
            Some(CapType::IoMem)
        );
        let auth = space.test_slot_cap(target, 5).expect("authority installs");
        assert_eq!(auth.cap_type, CapType::Authority);
        assert_eq!(
            auth.object_ref,
            AuthorityGrantClass::DeviceDma.as_u8() as u64
        );
        assert_eq!(
            space.test_slot_cap(target, 6).map(|c| c.cap_type),
            Some(CapType::VirtioDevice)
        );

        let page = rev_page();
        assert_eq!(published(&page, 0, packed_id).has_dma_scope, 1);
        let res = page
            .resolve(0, packed_id, ddenv::DDENV_CLASS_GENERIC, 0x61)
            .expect("record corroborates");
        let ResolvedClaim::Device { window_len, .. } = res else {
            panic!("device resolution");
        };
        assert_eq!(window_len, 3, "IoMem + authority + handle");
        let mut env = ddenv::Ddenv::new();
        env.corroborate(
            0,
            &page,
            res,
            0,
            packed_id,
            ddenv::DDENV_CLASS_GENERIC,
            0,
            4,
            7,
        );
        let d = &env.devices[0];
        assert_eq!(d.dma_authority_slot, 5);
        assert_eq!(d.handle_slot, 6);
    }

    /// Uncovered PCI, end to end: the mint suppresses the authority
    /// and the page/DDENV program now describes the run verbatim —
    /// no mislabeled alias, no empty handle tail.
    #[test]
    fn rev_uncovered_pci_agreement() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr) = add_target_root(&mut space, root);
        let DeviceId::Pci(bdf) = uncov_pci() else {
            panic!()
        };
        let packed_id = pci_bdf_packed(bdf);
        space
            .device_claim(&caller_cap, packed(0, packed_id), cptr, 4, 0, 7)
            .expect("uncovered claim succeeds — the mint suppresses the authority");

        assert_eq!(
            space.test_slot_cap(target, 4).map(|c| c.cap_type),
            Some(CapType::IoMem)
        );
        assert_eq!(
            space.test_slot_cap(target, 5).map(|c| c.cap_type),
            Some(CapType::VirtioDevice),
            "the handle lands directly after the mmio run"
        );
        assert!(
            space.test_slot_cap(target, 6).is_none(),
            "no authority installed"
        );

        let page = rev_page();
        assert_eq!(published(&page, 0, packed_id).has_dma_scope, 0);
        let res = page
            .resolve(0, packed_id, ddenv::DDENV_CLASS_GENERIC, 0x62)
            .expect("record corroborates");
        let ResolvedClaim::Device { window_len, .. } = res else {
            panic!("device resolution");
        };
        assert_eq!(window_len, 2, "IoMem + handle — no authority counted");
        let mut env = ddenv::Ddenv::new();
        env.corroborate(
            0,
            &page,
            res,
            0,
            packed_id,
            ddenv::DDENV_CLASS_GENERIC,
            0,
            4,
            7,
        );
        let d = &env.devices[0];
        assert_eq!(d.dma_authority_slot, ddenv::DDENV_SLOT_NONE);
        assert_eq!(d.handle_slot, 5, "the handle's REAL slot");
    }

    /// Declared-scope platform cell: declaration-gated, the authority
    /// installs after the mmio + irq run; the program agrees.
    #[test]
    fn rev_platform_declared_agreement() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr) = add_target_root(&mut space, root);
        space
            .device_claim(&caller_cap, packed(1, 52), cptr, 4, 0, 7)
            .expect("platform claim succeeds");

        assert_eq!(
            space.test_slot_cap(target, 4).map(|c| c.cap_type),
            Some(CapType::IoMem)
        );
        assert_eq!(
            space.test_slot_cap(target, 5).map(|c| c.cap_type),
            Some(CapType::Interrupt)
        );
        let auth = space
            .test_slot_cap(target, 6)
            .expect("platform authority installs");
        assert_eq!(auth.cap_type, CapType::Authority);
        assert_eq!(
            auth.object_ref,
            AuthorityGrantClass::DeviceDma.as_u8() as u64
        );
        assert_eq!(
            space.test_slot_cap(target, 7).map(|c| c.cap_type),
            Some(CapType::VirtioDevice)
        );

        let page = rev_page();
        assert_eq!(published(&page, 1, 52).has_dma_scope, 1);
        let res = page
            .resolve(1, 52, ddenv::DDENV_CLASS_GENERIC, 0x71)
            .expect("record corroborates");
        let ResolvedClaim::Device { window_len, .. } = res else {
            panic!("device resolution");
        };
        assert_eq!(window_len, 4, "IoMem + Interrupt + authority + handle");
        let mut env = ddenv::Ddenv::new();
        env.corroborate(0, &page, res, 1, 52, ddenv::DDENV_CLASS_GENERIC, 0, 4, 7);
        let d = &env.devices[0];
        assert_eq!(d.dma_authority_slot, 6);
        assert_eq!(d.handle_slot, 7);
        assert_eq!(d.irq[0].cap_slot, 5);
    }

    /// Scope-less platform cell: the declared conjunct fails at both
    /// sides — no authority installs, the page agrees, the handle
    /// lands at its real slot.
    #[test]
    fn rev_platform_bare_agreement() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr) = add_target_root(&mut space, root);
        space
            .device_claim(&caller_cap, packed(1, 53), cptr, 4, 0, 7)
            .expect("bare platform claim succeeds");

        assert_eq!(
            space.test_slot_cap(target, 4).map(|c| c.cap_type),
            Some(CapType::IoMem)
        );
        assert_eq!(
            space.test_slot_cap(target, 5).map(|c| c.cap_type),
            Some(CapType::Interrupt)
        );
        assert_eq!(
            space.test_slot_cap(target, 6).map(|c| c.cap_type),
            Some(CapType::VirtioDevice),
            "no authority — the handle follows the irq run"
        );

        let page = rev_page();
        assert_eq!(published(&page, 1, 53).has_dma_scope, 0);
        let res = page
            .resolve(1, 53, ddenv::DDENV_CLASS_GENERIC, 0x72)
            .expect("record corroborates");
        let ResolvedClaim::Device { window_len, .. } = res else {
            panic!("device resolution");
        };
        assert_eq!(window_len, 3, "IoMem + Interrupt + handle");
        let mut env = ddenv::Ddenv::new();
        env.corroborate(0, &page, res, 1, 53, ddenv::DDENV_CLASS_GENERIC, 0, 4, 7);
        let d = &env.devices[0];
        assert_eq!(d.dma_authority_slot, ddenv::DDENV_SLOT_NONE);
        assert_eq!(d.handle_slot, 6);
    }

    // ── (d) Single source + every consumer audited ─────────────────

    /// One predicate, consulted at exactly the mint and the fill;
    /// `resolve_protection` survives only at the assign-side
    /// coverage consults; the install gate and both DDENV consumers
    /// read the same bit.
    #[test]
    fn rev_single_source_and_consumers() {
        let iw = flat(&read_anchor(IOMMU_WIRING));
        assert_eq!(
            count(&iw, "pubfndma_scope_installable"),
            1,
            "exactly one predicate definition"
        );

        let space = flat(&read_anchor(SPACE));
        assert_eq!(
            count(
                &space,
                "letdma_covered=tree.map(|tree|dma_scope_installable(tree,&id)).unwrap_or(false);"
            ),
            1,
            "the mint consults the predicate exactly once"
        );
        // `resolve_protection` is gone from the claim arm — the only
        // call sites left are the two assign-side coverage consults
        // (correctly NOT switched: assignment covers an already-
        // claimed device on its own axis).
        assert_eq!(
            count(&space, "resolve_protection(tree,&device_id)"),
            2,
            "the assign-side consults survive verbatim (import + comment aside)"
        );
        // The install gate itself is untouched.
        assert!(
            space.contains("resources.dma_scope().is_some()&&dma_covered"),
            "the declared ∧ covered install gate drifted"
        );

        let fill = flat(&read_anchor(FILL));
        assert_eq!(
            count(
                &fill,
                "entry.has_dma_scope=(device.resources().dma_scope().is_some()&&crate::platform::iommu_wiring::dma_scope_installable(tree,&device.id()))asu8;"
            ),
            1,
            "the fill's declared ∧ covered join drifted"
        );

        // resolve() feeds the effective bit to window_len; corroborate
        // gates the authority slot + the handle slot on it.
        let inv = flat(&read_anchor(INVENTORY));
        assert!(
            inv.contains("rec.has_dma_scope!=0"),
            "resolve no longer consults the effective bit"
        );
        let dd = flat(&read_anchor(DDENV));
        assert!(
            dd.contains("ifrec.has_dma_scope!=0{")
                && dd.contains("entry.dma_authority_slot=slot;")
                && dd.contains("entry.handle_slot=slot;"),
            "corroborate's slot program drifted off the bit"
        );
        assert!(
            dd.contains("pubconstfndevice_window_len(mmio:&[crate::inventory::InvMmio],irq_count:u8,has_dma_scope:bool)->u16")
                || dd.contains("has_dma_scope:bool"),
            "device_window_len no longer takes the bit"
        );
    }

    /// Zero wire drift — versions, sentinels, and layouts are the
    /// frozen contract's own asserts re-checked at run time; the
    /// shared diffs are doc-only (the code needles above pin the
    /// consuming shapes verbatim).
    #[test]
    fn rev_wire_shape_verbatim() {
        assert_eq!(ddenv::DDENV_VERSION, 3);
        assert_eq!(ddenv::DDENV_SLOT_NONE, 0xFFFF);
        assert_eq!(crate::inventory::INVENTORY_VERSION, 2);
        assert_eq!(core::mem::size_of::<ddenv::Ddenv>(), 16 + 8 * 136 + 528);
        assert_eq!(core::mem::size_of::<ddenv::DdenvDevice>(), 136);
        assert_eq!(
            core::mem::size_of::<crate::inventory::InventoryPage>(),
            24 + 16 * 88 + 8 * 16
        );
        assert_eq!(core::mem::size_of::<crate::inventory::InvDevice>(), 88);
        // window_len semantics unchanged: irq + dma + handle + chunks.
        let mmio = [crate::inventory::InvMmio {
            phys: 0xFE00_0000,
            len: 0x1000,
        }];
        assert_eq!(ddenv::device_window_len(&mmio, 0, true), 3);
        assert_eq!(ddenv::device_window_len(&mmio, 0, false), 2);
    }

    // ── (e) The re-aim truthfulness ────────────────────────────────

    /// `r_m38_2`'s re-aimed cells are verified against an independent
    /// recomputation — the pin file's asserted literals are not
    /// trusted; the marker accumulation is counted, not assumed.
    #[test]
    fn rev_r_m38_2_reaim_truthful() {
        // Independent recomputation of the re-aimed cell: an
        // uncovered PCI record publishes bit 0, window_len counts
        // IoMem + handle only, corroborate names NONE + the real slot.
        let page = rev_page();
        let uncov = pci_bdf_packed(match uncov_pci() {
            DeviceId::Pci(bdf) => bdf,
            _ => panic!(),
        });
        assert_eq!(published(&page, 0, uncov).has_dma_scope, 0);
        let res = page
            .resolve(0, uncov, ddenv::DDENV_CLASS_GENERIC, 0x62)
            .expect("record corroborates");
        let ResolvedClaim::Device { window_len, .. } = res else {
            panic!("device resolution");
        };
        assert_eq!(window_len, 2);
        let mut env = ddenv::Ddenv::new();
        env.corroborate(0, &page, res, 0, uncov, ddenv::DDENV_CLASS_GENERIC, 0, 4, 7);
        assert_eq!(env.devices[0].dma_authority_slot, ddenv::DDENV_SLOT_NONE);
        assert_eq!(env.devices[0].handle_slot, 5);
        // The pin file asserts exactly this re-aimed shape — the
        // uncovered cell's bit/window_len/slot literals, verbatim.
        let m = flat(&read_anchor(M38_2));
        assert!(m.contains("page.devices[0].has_dma_scope,0,"));
        assert!(m.contains("window_len,2,\"IoMem+handle—noauthoritycounted\""));
        assert!(m.contains("d.dma_authority_slot,ddenv::DDENV_SLOT_NONE,"));
        assert!(m.contains("d.handle_slot,5,\"thehandle'srealslot\""));
        // Provenance: the re-aim markers accumulate — the deferred
        // provenance is kept, the new lane's is appended.
        let m_raw = read_anchor(M38_2);
        assert_eq!(count(&m_raw, "Re-aim (m38-2)"), 7);
        assert_eq!(count(&m_raw, "Re-aim (w10-ddenv-effective-scope)"), 8);
        // Its census needles name the predicate and the assign-side
        // survivor — and still pin the wire surface.
        assert!(m.contains("dma_scope_installable(tree,&id)"));
        assert!(m.contains("resolve_protection(tree,&device_id)"));
    }

    // ── (f) Findings — defect pins assert the FIXED shape ──────────

    /// F-W10D-REV-1 (n): the recount annotations' per-file split on
    /// the IMPL lane's own artifacts. Merge-base numstat nets
    /// +19/+1/+8 (gross 9i8d / 9i1d / 19i0d); both annotation sites
    /// claim +19/+2/+7. Total and cell are truthful — the split text
    /// is not. Expected-red today.
    #[test]
    fn defect_n_w10d_rev1_recount_split_attribution() {
        let lib = read_anchor(LIB);
        let side = read_anchor(LANE_SIDECAR);
        for (what, src) in [
            ("lib.rs recount comment", lib.as_str()),
            ("impl sidecar", side.as_str()),
        ] {
            assert!(
                src.contains("space.rs +1, inventory_fill +8")
                    || src.contains("space.rs +1 / inventory_fill +8")
                    || src.contains("+1, inventory_fill +8"),
                "{what} still misattributes the +28 split (+2/+7 claimed; +1/+8 measured)"
            );
        }
    }

    /// F-W10D-REV-2 (n): the impl sidecar's EXPECTED-RED never names
    /// the one NON-census sibling the consumption flips red —
    /// `r_wave4_corr_rev1::m38_2_ddenv_dispositions_hold`, which
    /// freezes the deferred cell's old verbatim fill line. Its
    /// re-aim at merge is integrator-owned; the disclosure should
    /// name it. Expected-red today.
    #[test]
    fn defect_n_w10d_rev2_sidecar_names_disposition_pin() {
        let side = read_anchor(LANE_SIDECAR);
        assert!(
            side.contains("m38_2_ddenv_dispositions_hold") || side.contains("r_wave4_corr_rev1"),
            "EXPECTED-RED still omits the semantic disposition pin the consumption flips"
        );
        // Counter-check: the pin really does freeze the OLD fill
        // line (the deferred cell), so it IS a consumption casualty.
        let w4 = flat(&read_anchor(WAVE4_REV1));
        assert!(
            w4.contains("entry.has_dma_scope=(device.resources().dma_scope().is_some()&&crate::platform::iommu_wiring::dma_scope_installable(tree,&device.id()))asu8"),
            "the wave4 disposition pin no longer freezes the deferred cell"
        );
    }

    // ── (g) Tracker census + bookkeeping ───────────────────────────

    /// TRACK-U `| ` census on this branch: this review's END row;
    /// the impl lane's row stands below it.
    #[test]
    fn rev_tracker_census() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(rows >=  625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w10-ddenv-effective-scope): fused-tip census */ /* Re-aim (rev-w10-ddenv-effective-scope): +1 review END row */
            "TRACK-U `| ` census drifted (+1: this review's END row)"
         /* heal (w25-heal-derived, r_rev_w10_ddenv::rev_tracker_census): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| rev-w10-ddenv-effective-scope |") || successor_admits(last_row)
        );
        // The impl lane's END row is intact just above.
        let penultimate = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .nth_back(1)
            .expect("the impl row");
        assert!(
            penultimate.starts_with("| w10-ddenv-effective-scope |")
                || successor_admits(penultimate)
        );
    }

    /// The review lane's own bookkeeping: pin mod admitted (MODS +
    /// ROWS + END decl), review doc + sidecar present, verdict string
    /// consistent across artifacts.
    #[test]
    fn rev_bookkeeping() {
        let lib = read_anchor(LIB);
        assert!(lib.contains("pub mod r_rev_w10_ddenv;"));
        assert!(lib.contains("\"r_rev_w10_ddenv\""));
        assert!(lib.contains("\"| rev-w10-ddenv-effective-scope |\""));
        let doc = read_anchor(REVIEW_DOC);
        assert!(doc.contains("SOUND"));
        assert!(doc.contains("F-W10D-REV-1") && doc.contains("F-W10D-REV-2"));
        let side = read_anchor(SIDECAR);
        assert!(side.contains("VERDICT: SOUND"));
        assert!(side.contains("F-W10D-REV-1") && side.contains("F-W10D-REV-2"));
        // The amendment's consumption record + the lane doc + the
        // lane's own pins are all in place (reviewed, not trusted —
        // the anchors above re-derive their content).
        assert!(anchor_path(AMENDMENT).exists());
        assert!(anchor_path(LANE_DOC).exists());
        assert!(anchor_path(LANE_PINS).exists());
    }
}
