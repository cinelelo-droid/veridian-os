//! w10-ddenv-effective-scope — the A-M38-2 named row-13 residual:
//! effective DMA scope in the DDENV/corroborate inventory.
//!
//! Row 13's deferred cell is closed by the cheapest path the
//! amendment named: `inventory_fill` now publishes `has_dma_scope`
//! as *declared ∧ covered* — a semantic narrowing of the
//! contract-internal bit, not a wire-shape change — and the join is
//! single-sourced at `platform::iommu_wiring::dma_scope_installable`,
//! the one predicate both the claim mint's `dma_covered` and the
//! page publication evaluate. DDENV code is untouched: the same
//! `device_window_len`/`corroborate` slot program now counts and
//! names exactly the slots the mint installs.
//!
//! Pin legs: (a) TRACK-U census + END row; (b) the
//! `dma_scope_installable` battery — covered PCI, uncovered PCI,
//! platform; (c) the effective publication — the page's bit per
//! record class; (d) the end-to-end agreement — the DDENV slot
//! program on the same tree the mint runs describes the minted run
//! verbatim (covered AND uncovered); (e) the single-source census
//! and the amendment's consumption record; (f) bookkeeping.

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
    use crate::platform::iommu_wiring::dma_scope_installable;
    use crate::platform::ownership;
    use crate::source_pins::{read_anchor, repo_root};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    /// Line numbers are SOF assertions only — every pin below matches
    /// needles, never offsets.
    const IOMMU_WIRING: &str = "kernel/src/platform/iommu_wiring.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const FILL: &str = "kernel/src/loader/inventory_fill.rs";
    const DDENV: &str = "shared/src/ddenv.rs";
    const INVENTORY: &str = "shared/src/inventory.rs";
    const AMENDMENT: &str = "docs/ring0/decisions/A-M38-2-DDENV-CORROBORATE-MINT.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LANE_DOC: &str = "docs/tracku/W10_DDENV_EFFECTIVE_SCOPE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w10-ddenv-effective-scope.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// Whitespace-stripped needle match.
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn count(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    /// (a) TRACK-U `| ` census on this branch: this lane's END row.
    #[test]
    fn tracker_census() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (corr-w10-ddenv-effective-scope): fused-tip census — rev 534 + exp-irq chain 3 + corr END row */ /* Re-aim (w10-ddenv-effective-scope): +1 lane END row */
            "TRACK-U `| ` census drifted (+1: this lane's END row)"
         /* heal (w25-heal-derived, r_w10_ddenv_effective_scope::tracker_census): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| w10-ddenv-effective-scope |")
                || crate::successor_admits(last_row)
        );
    }

    // ── The fixture: every row-13 verdict cell in one tree ──────────

    /// The covered PCI endpoint — a registered unit's `Exact` scope
    /// resolves it.
    fn covered_pci_id() -> DeviceId {
        DeviceId::Pci(PciBdf::new(0, 0x51, 2, 0).expect("bdf"))
    }

    /// The uncovered PCI endpoint — declares a scope no unit covers
    /// (row 13's record class).
    fn uncovered_pci_id() -> DeviceId {
        DeviceId::Pci(PciBdf::new(0, 0x50, 1, 0).expect("bdf"))
    }

    /// A namespace-1 platform record carrying a declared scope.
    fn platform_scope_id() -> DeviceId {
        DeviceId::platform(DECLARED_DEVICE_NAMESPACE, 10)
    }

    /// A namespace-1 platform record with no declared scope.
    fn platform_bare_id() -> DeviceId {
        DeviceId::platform(DECLARED_DEVICE_NAMESPACE, 11)
    }

    fn pci_bdf_packed(bdf: PciBdf) -> u64 {
        ((bdf.bus() as u64) << 16) | ((bdf.device() as u64) << 11) | ((bdf.function() as u64) << 8)
    }

    /// The claim tree for this lane: every `has_dma_scope` verdict —
    /// covered PCI (effective), uncovered PCI (declared but not
    /// covered), platform with a declared scope (declaration-gated),
    /// and platform with none — plus the covering unit and one
    /// authority record.
    fn authored_tree() -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        for (id, tag, mmio_base, scoped) in [
            (covered_pci_id(), 0x41u16, 0xFE85_0000u64, true),
            (uncovered_pci_id(), 0x31, 0xFE84_0000, true),
        ] {
            let DeviceId::Pci(bdf) = id else {
                panic!("pci fixture");
            };
            let mut dev = PlatformDevice::new(
                id,
                DeviceType::Generic(tag),
                DeviceCapabilities::from_bits(DeviceCapabilities::DMA),
                InterruptSource::PciMsi { bdf, message: 0 },
            )
            .try_with_mmio_window(mmio_base, 0x1000)
            .expect("mmio window");
            if scoped {
                dev = dev.with_dma_scope(DeviceScope::exact(id));
            }
            tree.register_device(dev).expect("pci endpoint registers");
        }
        for (id, tag, mmio_base, scoped, has_isa) in [
            (platform_scope_id(), 0x24u16, 0xFE86_0000u64, true, true),
            (platform_bare_id(), 0x25, 0xFE87_0000, false, false),
        ] {
            let DeviceId::Platform { namespace, .. } = id else {
                panic!("platform fixture");
            };
            let mut dev = PlatformDevice::new(
                id,
                DeviceType::Generic(tag),
                DeviceCapabilities::from_bits(DeviceCapabilities::DMA),
                InterruptSource::LegacyIsaLine { line: 7 },
            )
            .try_with_mmio_window(mmio_base, 0x1000)
            .expect("mmio window");
            if has_isa {
                // The PM-2 primary is not a declared source — the ISA
                // line enters `irq_sources()` only through this leg.
                dev = dev
                    .try_with_irq_source(InterruptSource::LegacyIsaLine { line: 7 })
                    .expect("isa line");
            }
            if scoped {
                dev = dev.with_dma_scope(DeviceScope::platform_namespace(namespace));
            }
            tree.register_device(dev)
                .expect("platform device registers");
        }
        tree.register_iommu(IommuUnit::new(
            IommuUnitId::new(0),
            DeviceScope::exact(covered_pci_id()),
        ))
        .expect("covering unit registers");
        tree.register_authority_record(AuthorityRecord::new(0, AuthorityGrantClass::VmHosting))
            .expect("authority record registers");
        Box::leak(Box::new(tree))
    }

    fn filled_page() -> InventoryPage {
        let mut page = InventoryPage::new();
        fill_inventory_page(&mut page, authored_tree());
        page
    }

    /// The published record for one packed claim target.
    fn published<'p>(page: &'p InventoryPage, ns: u64, id: u64) -> &'p crate::inventory::InvDevice {
        page.devices[..page.device_count as usize]
            .iter()
            .find(|d| d.namespace as u64 == ns && d.device_id == id)
            .expect("record published")
    }

    // ── (b) The predicate battery ───────────────────────────────────

    /// `dma_scope_installable` is the single coverage verdict: PCI iff
    /// `resolve_protection` → Covered; platform records gate on their
    /// declaration alone.
    #[test]
    fn dma_scope_installable_battery() {
        let tree = authored_tree();
        assert!(
            dma_scope_installable(tree, &covered_pci_id()),
            "unit-covered PCI scope installs"
        );
        assert!(
            !dma_scope_installable(tree, &uncovered_pci_id()),
            "uncovered PCI scope does not install"
        );
        assert!(
            dma_scope_installable(tree, &platform_scope_id()),
            "platform records gate on declaration alone"
        );
        assert!(
            dma_scope_installable(tree, &platform_bare_id()),
            "coverage verdict is installability — the bit's declared conjunct stays caller-side"
        );
        // An unregistered id never resolves.
        let missing = DeviceId::Pci(PciBdf::new(0, 0x77, 0, 0).expect("bdf"));
        assert!(
            !dma_scope_installable(tree, &missing),
            "unregistered device is not covered"
        );
    }

    // ── (c) The effective publication ───────────────────────────────

    /// The page carries the EFFECTIVE bit — declared ∧ covered —
    /// joined through the same predicate the mint consults.
    #[test]
    fn effective_scope_publication_pinned() {
        let page = filled_page();
        let cov = pci_bdf_packed(match covered_pci_id() {
            DeviceId::Pci(bdf) => bdf,
            _ => panic!(),
        });
        let uncov = pci_bdf_packed(match uncovered_pci_id() {
            DeviceId::Pci(bdf) => bdf,
            _ => panic!(),
        });
        assert_eq!(
            published(&page, 0, cov).has_dma_scope,
            1,
            "covered PCI: declared ∧ covered → effective"
        );
        assert_eq!(
            published(&page, 0, uncov).has_dma_scope,
            0,
            "uncovered PCI: declared but not covered → not effective"
        );
        assert_eq!(
            published(&page, 1, 10).has_dma_scope,
            1,
            "platform: declared → effective (declaration-gated verbatim)"
        );
        assert_eq!(
            published(&page, 1, 11).has_dma_scope,
            0,
            "platform: no declared scope → no bit, installability notwithstanding"
        );
    }

    // ── (d) End-to-end agreement: page ↔ DDENV ↔ mint ───────────────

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
        *CLAIM_TEST_DEVICE_TREE.lock() = Some(authored_tree());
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

    /// The covered cell, end to end: the page's effective bit, the
    /// DDENV slot program, and the minted window all name the same
    /// `Authority(DeviceDma)` install.
    #[test]
    fn covered_scope_ddenv_mint_agreement() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr) = add_target_root(&mut space, root);
        let DeviceId::Pci(bdf) = covered_pci_id() else {
            panic!();
        };
        let packed_id = pci_bdf_packed(bdf);
        const BASE: u16 = 4;
        space
            .device_claim(&caller_cap, packed(0, packed_id), cptr, BASE as u64, 0, 5)
            .expect("claim succeeds — the authority installs");

        // Minted reality: IoMem@4, Authority(DeviceDma)@5,
        // VirtioDevice handle@6.
        assert_eq!(
            space.test_slot_cap(target, 4).map(|c| c.cap_type),
            Some(CapType::IoMem)
        );
        let auth = space
            .test_slot_cap(target, 5)
            .expect("the authority slot installs");
        assert_eq!(auth.cap_type, CapType::Authority);
        assert_eq!(
            auth.object_ref,
            AuthorityGrantClass::DeviceDma.as_u8() as u64,
            "the minted authority is DeviceDma"
        );
        assert_eq!(
            space.test_slot_cap(target, 6).map(|c| c.cap_type),
            Some(CapType::VirtioDevice),
            "the handle lands after the authority"
        );

        // The same tree's publication describes the minted run
        // verbatim: effective bit set, window_len counts the authority,
        // the slot program names it and the handle's real slot.
        let page = filled_page();
        assert_eq!(published(&page, 0, packed_id).has_dma_scope, 1);
        let res = page
            .resolve(0, packed_id, ddenv::DDENV_CLASS_GENERIC, 0x41)
            .expect("the record corroborates");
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
            BASE,
            7,
        );
        let d = &env.devices[0];
        assert_eq!(d.dma_authority_slot, 5, "the authority's real slot");
        assert_eq!(d.handle_slot, 6, "the handle's real slot");
        assert_eq!(d.mmio[0].cap_slot, 4);
        assert_eq!(d.mmio[0].chunk_count, 1);
    }

    /// The consumed row-13 cell, end to end: on the SAME tree the mint
    /// suppresses the authority and the page now agrees — the DDENV
    /// window describes the minted run verbatim (no alias, no empty
    /// handle slot). The re-aimed asserts live in `r_m38_2`; this pin
    /// holds the consumption's own e2e shape.
    #[test]
    fn uncovered_scope_ddenv_mint_agreement() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr) = add_target_root(&mut space, root);
        let DeviceId::Pci(bdf) = uncovered_pci_id() else {
            panic!();
        };
        let packed_id = pci_bdf_packed(bdf);
        const BASE: u16 = 4;
        space
            .device_claim(&caller_cap, packed(0, packed_id), cptr, BASE as u64, 0, 5)
            .expect("claim succeeds — the mint suppresses only the authority");

        // Minted reality: IoMem@4, VirtioDevice handle@5, nothing@6 —
        // and the DDENV window now says exactly that.
        assert_eq!(
            space.test_slot_cap(target, 5).map(|c| c.cap_type),
            Some(CapType::VirtioDevice)
        );
        assert!(space.test_slot_cap(target, 6).is_none());

        let page = filled_page();
        assert_eq!(published(&page, 0, packed_id).has_dma_scope, 0);
        let res = page
            .resolve(0, packed_id, ddenv::DDENV_CLASS_GENERIC, 0x31)
            .expect("the record corroborates");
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
            BASE,
            7,
        );
        let d = &env.devices[0];
        assert_eq!(d.dma_authority_slot, ddenv::DDENV_SLOT_NONE);
        assert_eq!(d.handle_slot, 5, "the handle's real slot — no empty tail");
    }

    /// The declaration-gated platform cell, end to end: declared
    /// scope + platform id ⇒ effective, the authority installs at the
    /// counted slot.
    #[test]
    fn platform_scope_ddenv_mint_agreement() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr) = add_target_root(&mut space, root);
        const BASE: u16 = 4;
        space
            .device_claim(&caller_cap, packed(1, 10), cptr, BASE as u64, 0, 5)
            .expect("platform claim with declared scope succeeds");

        // Minted: IoMem@4, Interrupt(line 7)@5, Authority(DeviceDma)@6,
        // handle@7.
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
            .expect("the platform authority installs");
        assert_eq!(auth.cap_type, CapType::Authority);
        assert_eq!(
            auth.object_ref,
            AuthorityGrantClass::DeviceDma.as_u8() as u64
        );

        let page = filled_page();
        assert_eq!(published(&page, 1, 10).has_dma_scope, 1);
        let res = page
            .resolve(1, 10, ddenv::DDENV_CLASS_GENERIC, 0x24)
            .expect("the record corroborates");
        let ResolvedClaim::Device { window_len, .. } = res else {
            panic!("device resolution");
        };
        // IoMem + Interrupt + authority + handle.
        assert_eq!(window_len, 4);
        let mut env = ddenv::Ddenv::new();
        env.corroborate(0, &page, res, 1, 10, ddenv::DDENV_CLASS_GENERIC, 0, BASE, 7);
        let d = &env.devices[0];
        assert_eq!(d.dma_authority_slot, 6);
        assert_eq!(d.handle_slot, 7);
        assert_eq!(d.irq[0].cap_slot, 5);
    }

    // ── (e) Single-source census + the amendment record ─────────────

    /// The join is single-sourced: one definition in iommu_wiring,
    /// consulted at exactly the mint and the fill — and the mint's
    /// old verbatim `resolve_protection(tree, &id)` site is gone.
    #[test]
    fn single_source_census() {
        let iw = flat(&read_anchor(IOMMU_WIRING));
        assert_eq!(
            count(&iw, "pubfndma_scope_installable"),
            1,
            "exactly one predicate definition"
        );
        assert_eq!(
            count(&iw, "resolve_protection(tree,id)"),
            1,
            "the predicate wraps resolve_protection once"
        );

        let sp = flat(&read_anchor(SPACE));
        assert_eq!(
            count(&sp, "dma_scope_installable(tree,&id)"),
            1,
            "the mint consults the shared predicate once"
        );
        assert_eq!(
            count(&sp, "resolve_protection(tree,&id)"),
            0,
            "the old inline coverage call is gone from the mint"
        );

        let f = flat(&read_anchor(FILL));
        assert_eq!(
            count(
                &f,
                "crate::platform::iommu_wiring::dma_scope_installable(tree,&device.id())"
            ),
            1,
            "the fill consults the same predicate once"
        );

        // The published semantics are documented on the wire structs.
        let inv = flat(&read_anchor(INVENTORY));
        assert!(
            inv.contains("declaredAND"),
            "inventory doc names the effective semantics"
        );
        let dv = flat(&read_anchor(DDENV));
        assert!(
            dv.contains("declared∧covered"),
            "ddenv doc names the effective verdict"
        );
    }

    /// The amendment records the consumption: row 13's verdict cell
    /// names the lane, the consumption paragraph names the path, and
    /// the deferred language survives as history.
    #[test]
    fn amendment_consumption_recorded() {
        let d = flat(&read_anchor(AMENDMENT));
        for needle in [
            "wasDIVERGENT—deferred;CONSUMEDat`impl/w10-ddenv-effective-scope`",
            "Consumed—`impl/w10-ddenv-effective-scope`",
            "dma_scope_installable",
            "declared∧covered",
            "DDENV_SLOT_NONE",
            "r_w10_ddenv_effective_scope",
            // history survives
            "deferred",
            "INVENTORY_VERSION`v3",
        ] {
            assert!(d.contains(needle), "amendment doc missing: {needle}");
        }
    }

    /// Wire honesty: the consumption is a semantic narrowing — no
    /// version, layout, or sentinel changed.
    #[test]
    fn frozen_wire_verbatim() {
        let inv = read_anchor(INVENTORY);
        for needle in [
            "pub const INVENTORY_VERSION: u32 = 2;",
            "pub const INVENTORY_MAP_VADDR: u64 = 0x0000_7FFF_FE00_0000;",
            "pub has_dma_scope: u8,",
        ] {
            assert!(
                inv.contains(needle),
                "frozen inventory wire drifted: {needle}"
            );
        }
        let dv = read_anchor(DDENV);
        for needle in [
            "pub const DDENV_VERSION: u32 = 3;",
            "pub const DDENV_SLOT_NONE: u16 = 0xFFFF;",
            "pub dma_authority_slot: u16,",
            "pub handle_slot: u16,",
        ] {
            assert!(dv.contains(needle), "frozen ddenv wire drifted: {needle}");
        }
    }

    // ── (f) Bookkeeping ─────────────────────────────────────────────

    /// The ledger row is `## U-ledger`'s END row, the sidecar holds
    /// the gate tails, the lane doc names the consumption, and
    /// `pub mod r_w10_ddenv_effective_scope;` is lib.rs's last mod.
    #[test]
    fn bookkeeping() {
        let t = read_anchor(TRACKER);
        let last_row = t
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step | Branch"))
            .last()
            .expect("ledger rows missing");
        assert!(
            last_row.starts_with("| w10-ddenv-effective-scope |")
                || crate::successor_admits(last_row),
            "U-ledger END row is not `| w10-ddenv-effective-scope |` — got {last_row:?}"
        );

        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .last()
            .expect("no pub mod lines");
        assert!(
            last_mod.trim() == "pub mod r_w10_ddenv_effective_scope;"
                || crate::successor_admits(last_mod.trim()),
            "r_w10_ddenv_effective_scope is not lib.rs's last mod"
        );

        let sc = read_anchor(SIDECAR);
        for needle in [
            "lane=w10-ddenv-effective-scope",
            "BASE:",
            "BRANCH: impl/w10-ddenv-effective-scope",
            "GATES:",
            "VERDICT=",
            "cargo test",
            "check-abi-freeze",
        ] {
            assert!(sc.contains(needle), "sidecar missing `{needle}`");
        }

        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w10-ddenv-effective-scope",
            "A-M38-2",
            "row 13",
            "dma_scope_installable",
            "has_dma_scope",
            "effective",
            "Out of scope",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// repo_root is exercised so a stray relative path fails loudly.
    #[test]
    fn anchored_reads() {
        let p = repo_root().join(AMENDMENT);
        assert!(p.exists(), "amendment doc must exist at {p:?}");
    }
}
