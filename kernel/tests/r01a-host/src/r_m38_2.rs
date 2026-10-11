//! Lane m-38-2 (m/38-2-ddenv-amend): the A-M38-2 amendment pins — the
//! DDENV corroborate-vs-mint precondition divergence, the first 1.x
//! amendment lane.
//!
//!   * The shared precondition single-source the amendment adopts:
//!     `ddenv::CLAIM_IOMEM_MINT_BUDGET`, `ddenv::window_mintable`, and
//!     `ddenv::mint_precondition` — the mint's structural record
//!     preconditions — with `InventoryPage::resolve` consulting it and
//!     `cap/space.rs` aliasing/belting the same items (additive
//!     shared-code convergence; zero wire drift).
//!   * The fixed invariant (today's truth): **corroborate ⊆ mint** for
//!     the structural gates — `resolve` refuses every record shape the
//!     `SYS_DEVICE_CLAIM` install plan refuses (window mintability,
//!     declared-count bounds, the 192-chunk budget).
//!   * The row-13 cell, pinned verbatim as deferred at this lane and
//!     CONSUMED at `w10-ddenv-effective-scope` (`// Re-aim
//!     (w10-ddenv-effective-scope)`): `has_dma_scope` now publishes
//!     the EFFECTIVE verdict — declared ∧ covered through the
//!     single-sourced `dma_scope_installable` — so an IOMMU-uncovered
//!     PCI record publishes `has_dma_scope=0`, `dma_authority_slot=
//!     DDENV_SLOT_NONE`, and `handle_slot` naming the handle's real
//!     slot. The re-aimed asserts live here; the consumption's own
//!     pins are `r_w10_ddenv_effective_scope`.
//!   * Census: every `ddenv::*`/`inventory::*` check call site across
//!     `cap/space.rs` + `shared` is enumerated by name — a future
//!     unamended check site trips the count.
//!   * `pub mod r_m38_2;` is lib.rs's last mod, `| m-38-2 |` is the
//!     `## U-ledger` END row, and the sidecar holds the gate tails.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{
        CapabilitySpace, ClaimError, RootCspaceProfile, CLAIM_TEST_DEVICE_TREE,
    };
    use crate::ddenv;
    use crate::inventory::{
        InvAuthority, InvDevice, InvMmio, InventoryPage, ResolvedClaim, INVENTORY_MAX_MMIO,
    };
    use crate::inventory_fill::fill_inventory_page;
    use crate::mm::pmm::PMM;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::device_tree::{
        AuthorityGrantClass, AuthorityRecord, DeviceId, DeviceScope, DeviceTree, DeviceType,
        PlatformDevice,
    };
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::platform::ownership;
    use crate::source_pins::{read_anchor, repo_root};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    /// Line numbers are SOF assertions only — every pin below matches
    /// needles, never offsets.
    const DDENV: &str = "shared/src/ddenv.rs";
    const INVENTORY: &str = "shared/src/inventory.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const FILL: &str = "kernel/src/loader/inventory_fill.rs";
    const VM: &str = "kernel/src/vm.rs";
    const IOMMU_WIRING: &str = "kernel/src/platform/iommu_wiring.rs";
    const AMENDMENT: &str = "docs/ring0/decisions/A-M38-2-DDENV-CORROBORATE-MINT.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/m38_2_ddenv_amend.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// Whitespace-stripped needle match.
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn count(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    /// A 1-page window record — the honest authored shape.
    fn honest_record() -> InvDevice {
        InvDevice {
            device_id: 0,
            namespace: 1,
            class: ddenv::DDENV_CLASS_GENERIC,
            class_tag: 0x10,
            mmio_count: 1,
            irq_count: 1,
            non_isa_irq_count: 0,
            has_dma_scope: 0,
            mmio: [
                InvMmio {
                    phys: 0xFE80_0000,
                    len: 0x1000,
                },
                InvMmio { phys: 0, len: 0 },
                InvMmio { phys: 0, len: 0 },
                InvMmio { phys: 0, len: 0 },
            ],
            irq_lines: [11, 0],
            overflow: 0,
        }
    }

    fn page_with(rec: InvDevice) -> InventoryPage {
        let mut page = InventoryPage::new();
        page.devices[0] = rec;
        page.device_count = 1;
        page.authorities[0] = InvAuthority {
            record_id: 0,
            grant_class: 1,
            _reserved: [0; 7],
        };
        page.authority_count = 1;
        page
    }

    // ── The shared predicates (functional) ───────────────────────────

    /// The adopted convergence stands: the budget const, the per-window
    /// mint shape, and the record precondition — all `const`, all on
    /// the mounted production `ddenv`.
    #[test]
    fn shared_predicates_hold() {
        assert_eq!(ddenv::CLAIM_IOMEM_MINT_BUDGET, 192);

        // window_mintable — the mint's per-window shape, verbatim.
        assert!(ddenv::window_mintable(0xFE80_0000, 0x1000));
        assert!(
            !ddenv::window_mintable(0xFE80_0800, 0x1000),
            "misaligned phys"
        );
        assert!(!ddenv::window_mintable(0xFE80_0000, 0x800), "sub-page len");
        assert!(!ddenv::window_mintable(0xFE80_0000, 0), "zero len");
        assert!(
            !ddenv::window_mintable(u64::MAX - 0xFFF, 0x2000),
            "wrapping extent"
        );

        // mint_precondition — counts inside the published bounds.
        let mmio = honest_record().mmio;
        assert!(ddenv::mint_precondition(&mmio, 1, 1));
        assert!(
            !ddenv::mint_precondition(&mmio, (INVENTORY_MAX_MMIO + 1) as u8, 0),
            "declared count past the array"
        );
        assert!(
            !ddenv::mint_precondition(&mmio, 0, 3),
            "irq_count past DDENV_MAX_IRQ"
        );
        // An unmintable declared window refuses.
        let bad = [InvMmio {
            phys: 0xFE80_0800,
            len: 0x1000,
        }];
        assert!(!ddenv::mint_precondition(&bad, 1, 0));
        // The cumulative budget: 192 chunks admit, the 193rd refuses.
        // 0x4000_0000..+0x1800_0000 is 384 MiB of 2 MiB chunks = 192.
        let at = [InvMmio {
            phys: 0x4000_0000,
            len: 0x1800_0000,
        }];
        assert_eq!(ddenv::window_chunk_count(0x4000_0000, 0x1800_0000), 192);
        assert!(ddenv::mint_precondition(&at, 1, 0), "192 == budget admits");
        // +128 KiB past the boundary: 64 more page chunks → 256 > 192.
        let over = [InvMmio {
            phys: 0x4000_0000,
            len: 0x1820_0000,
        }];
        assert!(
            !ddenv::mint_precondition(&over, 1, 0),
            "over budget refuses"
        );
    }

    /// The fixed invariant's resolve half: every structural shape the
    /// mint plan refuses is refused by `InventoryPage::resolve` —
    /// corroborate ⊆ mint.
    #[test]
    fn resolve_refuses_what_mint_refuses() {
        // Honest record still resolves.
        let page = page_with(honest_record());
        assert!(matches!(
            page.resolve(1, 0, ddenv::DDENV_CLASS_GENERIC, 0x10),
            Some(ResolvedClaim::Device {
                index: 0,
                window_len: 3
            })
        ));

        let cells: [(fn(&mut InvDevice), &str); 7] = [
            (
                |r: &mut InvDevice| r.mmio[0].phys = 0xFE80_0800,
                "misaligned phys",
            ),
            (|r: &mut InvDevice| r.mmio[0].len = 0x800, "sub-page len"),
            (|r: &mut InvDevice| r.mmio[0].len = 0, "zero len"),
            (
                |r: &mut InvDevice| r.mmio[0].len = u64::MAX - r.mmio[0].phys + 1,
                "wrapping extent",
            ),
            (
                |r: &mut InvDevice| r.mmio_count = (INVENTORY_MAX_MMIO + 1) as u8,
                "mmio_count past bound",
            ),
            (|r: &mut InvDevice| r.irq_count = 3, "irq_count past bound"),
            (
                |r: &mut InvDevice| {
                    r.mmio[0].phys = 0x4000_0000;
                    r.mmio[0].len = 0x1820_0000;
                },
                "chunk budget exceeded",
            ),
        ];
        for (mutate, name) in cells {
            let mut rec = honest_record();
            mutate(&mut rec);
            let page = page_with(rec);
            assert!(
                page.resolve(1, 0, ddenv::DDENV_CLASS_GENERIC, 0x10)
                    .is_none(),
                "resolve must refuse an unmintable record: {name}"
            );
        }
    }

    // ── Functional end-to-end: both sides of the same record ─────────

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

    /// The claim tree for this lane: one PCI endpoint whose declared
    /// DMA scope has NO covering IOMMU unit (row 13's record — now
    /// exercising the consumed effective publication), and one
    /// platform device carrying a 193-chunk window (the over-budget
    /// record).
    fn authored_tree() -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        let uncovered_id = DeviceId::Pci(PciBdf::new(0, 0x50, 1, 0).expect("bdf"));
        tree.register_device(
            PlatformDevice::new(
                uncovered_id,
                DeviceType::Generic(0x31),
                DeviceCapabilities::from_bits(DeviceCapabilities::DMA),
                InterruptSource::PciMsi {
                    bdf: PciBdf::new(0, 0x50, 1, 0).expect("bdf"),
                    message: 0,
                },
            )
            .try_with_mmio_window(0xFE84_0000, 0x1000)
            .expect("mmio window")
            .with_dma_scope(DeviceScope::exact(uncovered_id)),
        )
        .expect("uncovered-scope endpoint registers");
        let over_id =
            DeviceId::platform(crate::platform::device_tree::DECLARED_DEVICE_NAMESPACE, 9);
        tree.register_device(
            PlatformDevice::new(
                over_id,
                DeviceType::Generic(0x22),
                DeviceCapabilities::from_bits(0),
                InterruptSource::LegacyIsaLine { line: 4 },
            )
            // 386 MiB on a 2 MiB-aligned base = 193 chunk mints — the
            // 193rd is over `CLAIM_IOMEM_MINT_BUDGET`.
            .try_with_mmio_window(0x4000_0000, 0x1820_0000)
            .expect("over-budget mmio window"),
        )
        .expect("over-budget device registers");
        tree.register_authority_record(AuthorityRecord::new(0, AuthorityGrantClass::VmHosting))
            .expect("authority record registers");
        Box::leak(Box::new(tree))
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

    /// The convergence, end to end: the same over-budget record that
    /// the mint refuses (`ClaimError::Failed` at the plan loop) is the
    /// record the corroborate side refuses at `resolve` — both sides
    /// of the fill produce the same verdict on the same shape.
    #[test]
    fn over_budget_record_refused_by_both_sides() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (_target, cptr) = add_target_root(&mut space, root);

        // Mint side: the claim fails terminally, nothing installed.
        let err = space
            .device_claim(&caller_cap, packed(1, 9), cptr, 0, 0, 5)
            .expect_err("over-budget claim refuses");
        assert_eq!(err, ClaimError::Failed);

        // Corroborate side: the fill publishes the record honestly and
        // resolve refuses it — before this amendment it corroborated a
        // window the mint could never install.
        let mut page = InventoryPage::new();
        fill_inventory_page(&mut page, authored_tree());
        let idx = page.devices[..page.device_count as usize]
            .iter()
            .position(|d| d.namespace == 1 && d.device_id == 9)
            .expect("over-budget record published");
        assert!(
            page.resolve(1, 9, page.devices[idx].class, page.devices[idx].class_tag)
                .is_none(),
            "resolve refuses the same over-budget record"
        );
    }

    /// The consumed row-13 cell, re-aimed to the truthful shape: an
    /// IOMMU-uncovered PCI endpoint declaring a scope still mints NO
    /// `Authority(DeviceDma)`, and the page now agrees — `has_dma_scope`
    /// publishes the EFFECTIVE verdict (declared ∧ covered), so the
    /// DDENV slot program names `DDENV_SLOT_NONE` for the authority and
    /// the handle's real slot for the handle. The `Re-aim (m38-2)`
    /// markers keep their provenance; the consumption re-aim carries
    /// `Re-aim (w10-ddenv-effective-scope)`.
    #[test]
    fn uncovered_scope_ddenv_slot_program_pinned() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr) = add_target_root(&mut space, root);
        let pci_id = PciBdf::new(0, 0x50, 1, 0).expect("bdf");
        let packed_id = ((pci_id.bus() as u64) << 16)
            | ((pci_id.device() as u64) << 11)
            | ((pci_id.function() as u64) << 8);
        const BASE: u16 = 4;
        space
            .device_claim(&caller_cap, packed(0, packed_id), cptr, BASE as u64, 0, 5)
            .expect("claim succeeds — the mint suppresses only the authority");

        // Minted reality: IoMem@4, VirtioDevice handle@5, nothing@6.
        assert_eq!(
            space.test_slot_cap(target, 4).map(|c| c.cap_type),
            Some(CapType::IoMem)
        );
        assert_eq!(
            space.test_slot_cap(target, 5).map(|c| c.cap_type),
            Some(CapType::VirtioDevice),
            "the handle — DDENV's handle_slot now names it truthfully"
        );
        assert!(
            space.test_slot_cap(target, 6).is_none(),
            "no authority was minted — and no slot claims one was"
        );

        // Corroborate side on the SAME tree's publication.
        let mut page = InventoryPage::new();
        fill_inventory_page(&mut page, authored_tree());
        assert_eq!(page.devices[0].device_id, packed_id);
        // Re-aim (m38-2) Re-aim (w10-ddenv-effective-scope): the page
        // publishes the EFFECTIVE bit — declared but uncovered ⇒ 0.
        assert_eq!(
            page.devices[0].has_dma_scope, 0,
            "page publishes the effective bit — declared but uncovered"
        );
        let res = page
            .resolve(0, packed_id, ddenv::DDENV_CLASS_GENERIC, 0x31)
            .expect("the record corroborates");
        let ResolvedClaim::Device { window_len, .. } = res else {
            panic!("device resolution");
        };
        // Re-aim (m38-2) Re-aim (w10-ddenv-effective-scope): window_len
        // counts only what the mint installs — IoMem + handle.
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
        // Re-aim (m38-2) Re-aim (w10-ddenv-effective-scope): the slot
        // program describes the minted run — no authority, the handle
        // at its real slot.
        assert_eq!(
            d.dma_authority_slot,
            ddenv::DDENV_SLOT_NONE,
            "no authority installed — not installed, not an alias"
        );
        assert_eq!(d.handle_slot, 5, "the handle's real slot");
        assert_eq!(d.mmio[0].cap_slot, 4);
        assert_eq!(d.mmio[0].chunk_count, 1);
    }

    // ── Mechanical census: every check site enumerated by name ───────

    /// Every `ddenv::*`/`inventory::*` check call site in cap/space.rs
    /// and the shared sources, by name — a future unamended check site
    /// trips the counts.
    #[test]
    fn divergence_census_enumerated() {
        let sp = read_anchor(SPACE);
        let spf = flat(&sp);
        // cap/space.rs — the mint's shared-enumerator call sites.
        // 7 occurrences of `veridian_shared::ddenv::`: the budget alias,
        // the two size-bits gates, the window belt, the chunk
        // enumerator, the capacity count, and the doc reference.
        assert_eq!(count(&spf, "veridian_shared::ddenv::"), 7);
        for needle in [
            "veridian_shared::ddenv::CLAIM_IOMEM_MINT_BUDGETasusize",
            "veridian_shared::ddenv::IOMEM_CHUNK_SIZE_BITS.contains(&object_size_bits)",
            "veridian_shared::ddenv::IOMEM_CHUNK_SIZE_BITS.contains(&size_bits)",
            "!veridian_shared::ddenv::window_mintable(window.phys(),len)",
            "veridian_shared::ddenv::iomem_chunk_size_bits(chunk_phys",
            "veridian_shared::ddenv::window_chunk_count(w.phys(),w.len())",
        ] {
            assert!(spf.contains(needle), "mint site missing: {needle}");
        }
        // The mint-side check sites' own names — the precondition set
        // corroborate is reconciled against.
        for needle in [
            "decode_claim_target",
            "fndevice_claim(",
            "Some(RootCspaceProfile::SystemManager)",
            "ownership::claim_state",
            "resolve_dest_cnode",
            // Re-aim (m38-2) Re-aim (w10-ddenv-effective-scope): the
            // mint's coverage call now goes through the shared
            // predicate; `resolve_protection` survives on the
            // assign-side sites only.
            "dma_scope_installable(tree,&id)",
            "resolve_protection(tree,&device_id)",
            "resources.dma_scope().is_some()&&dma_covered",
            "ClaimSlot::Authority(AuthorityGrantClass::DeviceDma)",
            "InterruptSource::LegacyIsaLine{line}",
            "mmio_mints>MAX_CLAIM_IOMEM_MINTS",
            "destination_slot_is_empty",
            "claim_inventory_tree()",
        ] {
            assert!(spf.contains(needle), "mint-side check missing: {needle}");
        }

        // shared/src/inventory.rs — the corroborate gate set + the new
        // consult. `crate::ddenv::` occurs exactly 4 times: the
        // authority-class tag, the precondition consult, the window_len
        // resolver, and the test glob import.
        let inv = flat(&read_anchor(INVENTORY));
        assert_eq!(count(&inv, "crate::ddenv::"), 4);
        for needle in [
            "self.dropped_authorities!=0",
            "self.dropped_devices!=0",
            "d.namespace==namespace&&d.device_id==record_id",
            "rec.overflow!=0",
            "class!=rec.class||class_tag!=rec.class_tag",
            "class!=crate::ddenv::DDENV_CLASS_AUTHORITY",
            "class_tag!=rec.grant_classasu16",
            "crate::ddenv::mint_precondition(&rec.mmio,rec.mmio_count,rec.irq_count)",
            "crate::ddenv::device_window_len(",
            ".min(INVENTORY_MAX_DEVICES)",
            ".min(INVENTORY_MAX_AUTHORITIES)",
        ] {
            assert!(inv.contains(needle), "corroborate check missing: {needle}");
        }

        // shared/src/ddenv.rs — the corroborate slot program + the
        // shared precondition items.
        let dv = flat(&read_anchor(DDENV));
        for needle in [
            "pubconstCLAIM_IOMEM_MINT_BUDGET:u64=192;",
            "pubconstfnwindow_mintable(phys:u64,len:u64)->bool",
            "pubconstfnmint_precondition(",
            "mints>CLAIM_IOMEM_MINT_BUDGET",
            "pubconstfndevice_window_len(",
            "rec.has_dma_scope!=0",
            "min(DDENV_MAX_MMIO)",
            "min(DDENV_MAX_IRQ)",
            "slot.checked_add(chunk_count)", /* Re-aim (corr-w25-shared): checked refuse-whole run */
            "slot.checked_add(1)", /* Re-aim (corr-w25-shared): checked refuse-whole run */
            "u16::try_from(chunks).unwrap_or(u16::MAX)",
            "DDENV_SLOT_NONE:u16=0xFFFF",
            "DDENV_VERSION:u32=3", // Re-aim (spawn-runv): v3 carries DdenvArgs
            "IOMEM_CHUNK_SIZE_BITS:[u8;3]=[30,21,12]",
        ] {
            assert!(dv.contains(needle), "ddenv site missing: {needle}");
        }

        // inventory_fill — the serialization that reconciles the two
        // sides; `has_dma_scope` now carries the effective verdict
        // (declared ∧ covered) through the shared predicate — the
        // row-13 consumption's verbatim site.
        let f = flat(&read_anchor(FILL));
        for needle in [
            "entry.has_dma_scope=(device.resources().dma_scope().is_some()&&crate::platform::iommu_wiring::dma_scope_installable(tree,&device.id()))asu8;",
            "INV_DEV_MMIO_TRUNCATED",
            "INV_DEV_IRQ_TRUNCATED",
            "page.dropped_devices",
            "page.dropped_authorities",
            "InterruptSource::LegacyIsaLine{line}",
            "source.synthetic()",
        ] {
            assert!(f.contains(needle), "fill site missing: {needle}");
        }

        // Re-aim (w10-ddenv-effective-scope): the single-sourced
        // coverage predicate both sides consult.
        let iw = flat(&read_anchor(IOMMU_WIRING));
        for needle in [
            "pubfndma_scope_installable<constN:usize>(tree:&DeviceTree<N>,id:&DeviceId)->bool",
            "DeviceId::Pci(_)=>matches!(",
            "DeviceId::Platform{..}=>true",
        ] {
            assert!(iw.contains(needle), "iommu_wiring site missing: {needle}");
        }

        // kernel/src/vm.rs — the third `IOMEM_CHUNK_SIZE_BITS` consumer
        // (map-side twin gate), enumerated so the shared set stays
        // complete.
        let vm = flat(&read_anchor(VM));
        assert!(
            vm.contains("IOMEM_CHUNK_SIZE_BITS.contains"),
            "vm.rs size-bits gate missing"
        );
    }

    /// The amendment doc exists and names every divergent cell and the
    /// converged items — the §8 record.
    #[test]
    fn amendment_doc_names_every_cell() {
        let d = flat(&read_anchor(AMENDMENT));
        for needle in [
            "A-M38-2",
            "RECORDED",
            "Surfacetouched",
            // divergent cells
            "dma_covered",
            "has_dma_scope",
            "resolve_protection",
            "MAX_CLAIM_IOMEM_MINTS",
            "window_mintable",
            "mint_precondition",
            "CLAIM_IOMEM_MINT_BUDGET",
            "rec.overflow!=0",
            "dropped_devices",
            "dropped_authorities",
            "class_tag",
            "saturating",
            "DDENV_SLOT_NONE",
            // deferred disposition
            "deferred",
            "INVENTORY_VERSION`v3", // wire-shape alternative named
            "ABI-2.0",
            // verbatim surfaces
            "shared/src/ddenv.rs",
            "shared/src/inventory.rs",
            "cap/space.rs",
            "inventory_fill.rs",
            "DDENV_VERSION=2",
        ] {
            assert!(d.contains(needle), "amendment doc missing cell: {needle}");
        }
    }

    /// Wire honesty: the amendment is additive — no frozen layout,
    /// version, or sentinel changed.
    #[test]
    fn frozen_wire_verbatim() {
        let dv = read_anchor(DDENV);
        for needle in [
            "pub const DDENV_VERSION: u32 = 3;", // Re-aim (spawn-runv)
            "pub const DDENV_SLOT_NONE: u16 = 0xFFFF;",
            "pub const DDENV_MAP_VADDR: u64 = 0x0000_7FFF_FD00_0000;",
        ] {
            assert!(dv.contains(needle), "frozen ddenv wire drifted: {needle}");
        }
        let inv = read_anchor(INVENTORY);
        for needle in [
            "pub const INVENTORY_VERSION: u32 = 2;",
            "pub const INVENTORY_MAP_VADDR: u64 = 0x0000_7FFF_FE00_0000;",
            "pub const INV_DEV_MMIO_TRUNCATED: u32 = 1 << 0;",
        ] {
            assert!(
                inv.contains(needle),
                "frozen inventory wire drifted: {needle}"
            );
        }
    }

    /// The ledger row is `## U-ledger`'s END row, the sidecar holds the
    /// gate tails, and `pub mod r_m38_2;` is lib.rs's last mod.
    #[test]
    fn ledger_sidecar_own_mod_last() {
        let t = read_anchor(TRACKER);
        let last_row = t
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step | Branch"))
            .last()
            .expect("ledger rows missing");
        assert!(
            last_row.starts_with("| m-38-2 |")
                || last_row.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last_row.starts_with("| U4 |") || last_row.starts_with("| wave-4-rev |") || last_row.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last_row.starts_with("| G25 |")
                || last_row.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last_row.starts_with("| U4 |") || last_row.starts_with("| wave-4-rev |") || last_row.starts_with("| U37 |") || last_row.starts_with("| U38 |") || last_row.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */  || last_row.starts_with("| G27 |") /* Re-aim (g27) */ || last_row. starts_with("| U39 |") /* Re-aim (u39) */ || crate::successor_admits(last_row), /* Re-aim (merge class-rrc) */
            "U-ledger END row is not `| m-38-2 |` — got {last_row:?}"
        );
        let sc = read_anchor(SIDECAR);
        for needle in ["lane=m-38-2", "VERDICT=", "cargo test", "check-abi-freeze"] {
            assert!(sc.contains(needle), "sidecar missing `{needle}`");
        }
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .last()
            .expect("no pub mod lines");
        assert!(
            last_mod.trim() == "pub mod r_m38_2;"
                || last_mod.trim() == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || last_mod.trim() == "pub mod r_u4;" || last_mod.trim() == "pub mod r_wave4_rev;" ||  last_mod.trim() == "pub mod r_wave4_corr;" /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */  || last_mod.trim() == "pub mod r_g25;" /* Re-aim (g25) */
                || last_mod.trim() == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || last_mod.trim() == "pub mod r_u4;" || last_mod.trim() == "pub mod r_wave4_rev;" || last_mod.trim() == "pub mod r_u37;" || last_mod.trim() == "pub mod r_u38;" || last_mod.trim() == "pub mod r_g26;" || last_mod.trim() == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */  || last_mod.trim() == "pub mod r_g27;" /* Re-aim (g27) */ || last_mod.trim() == "pub mod r_u38;" || last_mod.trim() == "pub mod r_g26;" || last_mod.trim() == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */  || last_mod.trim() == "pub mod r_g27;" /* Re-aim (g27) */ || last_mod.trim() == "pub mod r_u39;" /* Re-aim (u39) */ || crate::successor_admits(last_mod.trim()), /* Re-aim (merge class-rrc) */
            "r_m38_2 is not lib.rs's last mod"
        );
    }

    /// Re-aim bookkeeping: every `Re-aim (m38-2)` marker in this file
    /// sits inside assert args on the row-13 pin — the provenance of
    /// the deferred shape; the `Re-aim (w10-ddenv-effective-scope)`
    /// markers sit beside them on the consumed shape.
    #[test]
    fn re_aims_equal_or_greater() {
        let me = read_anchor("kernel/tests/r01a-host/src/r_m38_2.rs");
        assert!(
            count(&me, "Re-aim (m38-2)") >= 2,
            "the row-13 pins carry their re-aim markers"
        );
        assert!(
            count(&me, "Re-aim (w10-ddenv-effective-scope)") >= 2,
            "the consumption re-aim carries its markers"
        );
    }

    /// repo_root is exercised so a stray relative path fails loudly.
    #[test]
    fn anchored_reads() {
        let p = repo_root().join(AMENDMENT);
        assert!(p.exists(), "amendment doc must exist at {p:?}");
    }
}
