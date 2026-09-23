//! Phase 24.8d — adversarial-review F-5 corrective pins + Phase-25 deferral
//! follow-ups.
//!
//! F-5 finding: `loader/inventory.rs::fill` truncated the published
//! inventory silently — `device_count >= 16` / `irq_count >= 2` broke out
//! of the publication loops with no error, no counter, no flag on the
//! page. A truncated INVT page then *lied* to init: the published set no
//! longer equaled the claimable set.
//!
//! The ratified fix (option a): the v2 header carries
//! `dropped_devices`/`dropped_authorities` and `InvDevice::overflow`
//! flags per-record resource truncation; `resolve()` fails closed on all
//! of it. The serialization core moved to `loader/inventory_fill.rs`
//! (pure `DeviceTree` -> `InventoryPage`) so this harness pins the exact
//! production logic. Published-vs-installed reconciliation: the claim
//! installs one `Interrupt` cap per declared ISA source
//! (`cap/space.rs`, another lane) — the per-record bounds are asserted
//! equal to the tree's own (`MAX_IRQ_SOURCES`/`MAX_MMIO_WINDOWS`/
//! `MAX_AUTHORITY_RECORDS` ≤ the page bounds, const-asserted at the fill
//! site), so the page can always publish everything the claim installs;
//! the overflow bits guard against future drift.
//!
//! Mutation criteria: reintroducing a silent `break`/`continue` on the
//! capacity checks, dropping the `dropped_*` accounting, or letting
//! `resolve()` answer a claim off a truncated page fails a pin.

#[cfg(test)]
mod tests {
    use crate::ddenv::*;
    use crate::inventory::{
        INV_DEV_IRQ_TRUNCATED, INV_DEV_MMIO_TRUNCATED, INVENTORY_MAX_AUTHORITIES,
        INVENTORY_MAX_DEVICES, INVENTORY_MAX_IRQ, INVENTORY_MAX_MMIO, INVENTORY_VERSION,
        InvDevice, InvMmio, InventoryPage, ResolvedClaim,
    };
    use crate::inventory_fill::fill_inventory_page;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::device_tree::{
        DECLARED_DEVICE_NAMESPACE, DeviceId, DeviceTree, DeviceType, MAX_AUTHORITY_RECORDS,
        MAX_IRQ_SOURCES, MAX_MMIO_WINDOWS, PlatformDevice,
    };
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::source_pins::read_anchor;

    const KERNEL_INVENTORY: &str = "kernel/src/loader/inventory.rs";
    const KERNEL_FILL: &str = "kernel/src/loader/inventory_fill.rs";
    const SHARED_INVENTORY: &str = "shared/src/inventory.rs";
    const KERNEL_SPACE: &str = "kernel/src/cap/space.rs";

    const TEST_TAG: u16 = 0x10;

    /// A claimable (namespace-1) declared record: one MMIO window at a
    /// per-id offset (the tree rejects overlapping windows), one ISA line.
    fn claimable_device(identifier: u64, tag: u16) -> PlatformDevice {
        PlatformDevice::new(
            DeviceId::platform(DECLARED_DEVICE_NAMESPACE, identifier),
            DeviceType::Generic(tag),
            DeviceCapabilities::from_bits(DeviceCapabilities::INTERRUPT),
            InterruptSource::LegacyIsaLine { line: 11 },
        )
        .try_with_mmio_window(0xFC00_0000 + identifier * 0x1000, 0x1000)
        .expect("non-overlapping window")
        .try_with_irq_source(InterruptSource::LegacyIsaLine { line: 11 })
        .expect("ISA source fits")
    }

    /// The 24.8d pin that matters most: an over-full claimable set must
    /// be *published as truncated* — the header counts the drop and
    /// `resolve()` then refuses every device claim (fail closed), never
    /// silently resolving the first 16 while hiding the 17th.
    #[test]
    fn r24_8d_fill_counts_dropped_claimable_devices_and_fails_closed() {
        let mut tree = DeviceTree::<64>::new();
        for id in 0..17u64 {
            tree.register_device(claimable_device(id, TEST_TAG))
                .expect("tree has room");
        }
        let mut page = InventoryPage::new();
        fill_inventory_page(&mut page, &tree);

        assert_eq!(page.device_count as usize, INVENTORY_MAX_DEVICES);
        assert_eq!(page.dropped_devices, 1, "the 17th claimable record is counted, not lost");
        // Fail closed: a record that IS published still refuses to resolve
        // — the page as a whole is untrustworthy.
        assert_eq!(page.devices[0].device_id, 0);
        assert!(
            page.resolve(1, 0, DDENV_CLASS_GENERIC, TEST_TAG).is_none(),
            "resolve() must fail closed on a truncated device set"
        );
        assert!(
            page.resolve(1, 16, DDENV_CLASS_GENERIC, TEST_TAG).is_none(),
            "the dropped record never resolves"
        );
    }

    /// Exact-fit boundary: all claimable records publish and resolve —
    /// the accounting exists for honesty, not to weaken the happy path.
    #[test]
    fn r24_8d_fill_exact_fit_publishes_fully() {
        let mut tree = DeviceTree::<64>::new();
        for id in 0..16u64 {
            tree.register_device(claimable_device(id, TEST_TAG))
                .expect("tree has room");
        }
        let mut page = InventoryPage::new();
        fill_inventory_page(&mut page, &tree);

        assert_eq!(page.device_count, 16);
        assert_eq!(page.dropped_devices, 0);
        assert_eq!(page.dropped_authorities, 0);
        for id in 0..16u64 {
            let res = page
                .resolve(1, id, DDENV_CLASS_GENERIC, TEST_TAG)
                .unwrap_or_else(|| panic!("claimable record {id} must resolve"));
            let ResolvedClaim::Device { index, window_len } = res else {
                panic!("device claims resolve to Device");
            };
            assert_eq!(page.devices[index].device_id, id);
            // 1 MMIO + 1 ISA IRQ + no DMA scope + handle = 3 slots.
            assert_eq!(window_len, 3);
        }
    }

    /// Unclaimable records (firmware namespace-0 bookkeeping, non-segment-0
    /// PCI) are neither published nor counted — only claimable drops count.
    #[test]
    fn r24_8d_fill_skips_unclaimable_records() {
        let mut tree = DeviceTree::<64>::new();
        // 20 namespace-0 records would overflow the page if published;
        // they must not count toward dropped_devices.
        for id in 0..20u64 {
            tree.register_device(
                PlatformDevice::new(
                    DeviceId::platform(0, id),
                    DeviceType::Generic(0x1),
                    DeviceCapabilities::from_bits(DeviceCapabilities::INTERRUPT),
                    InterruptSource::LegacyIsaLine { line: 0 },
                )
                .try_with_mmio_window(0xFE00_0000 + id * 0x1000, 0x1000)
                .expect("non-overlapping window"),
            )
            .expect("tree has room");
        }
        // One non-segment-0 PCI device — unclaimable (claim decode is
        // segment-0 only), not published, not dropped.
        tree.register_device(
            PlatformDevice::new(
                DeviceId::pci(PciBdf::new(1, 0, 4, 0).expect("valid bdf")),
                DeviceType::Generic(0x30),
                DeviceCapabilities::from_bits(DeviceCapabilities::INTERRUPT),
                InterruptSource::LegacyIsaLine { line: 0 },
            ),
        )
        .expect("tree has room");
        let mut page = InventoryPage::new();
        fill_inventory_page(&mut page, &tree);
        assert_eq!(page.device_count, 0);
        assert_eq!(page.dropped_devices, 0);
    }

    /// Per-record honesty: `overflow` flags the record whose declared
    /// resource set exceeded its published arrays — the claim for THAT
    /// record fails closed while a clean sibling still resolves.
    #[test]
    fn r24_8d_resolve_refuses_per_record_overflow() {
        let mut page = InventoryPage::new();
        for (index, overflow) in [INV_DEV_IRQ_TRUNCATED, 0u32].iter().enumerate() {
            page.devices[index] = InvDevice {
                device_id: index as u64,
                namespace: 1,
                class: DDENV_CLASS_GENERIC,
                class_tag: TEST_TAG,
                mmio_count: 1,
                irq_count: 0,
                non_isa_irq_count: 0,
                has_dma_scope: 0,
                mmio: [
                    InvMmio {
                        phys: 0xFC00_0000 + index as u64 * 0x1000,
                        len: 0x1000,
                    },
                    InvMmio { phys: 0, len: 0 },
                    InvMmio { phys: 0, len: 0 },
                    InvMmio { phys: 0, len: 0 },
                ],
                irq_lines: [0; INVENTORY_MAX_IRQ],
                overflow: *overflow,
            };
        }
        page.device_count = 2;
        // The flagged record refuses; the clean sibling still resolves —
        // truncation is scoped to what is actually incomplete.
        assert!(
            page.resolve(1, 0, DDENV_CLASS_GENERIC, TEST_TAG).is_none(),
            "a record that under-published its ISA lines is unclaimable"
        );
        assert!(
            page.resolve(1, 1, DDENV_CLASS_GENERIC, TEST_TAG).is_some(),
            "a complete sibling record still resolves"
        );
        let _ = INV_DEV_MMIO_TRUNCATED; // the MMIO twin constant exists
    }

    /// The dropped counter is scoped per kind: truncated authorities
    /// close namespace-2 claims while a complete device set still
    /// resolves — each published array is independently trustworthy.
    #[test]
    fn r24_8d_resolve_scopes_dropped_counters_per_kind() {
        let mut page = InventoryPage::new();
        page.devices[0] = InvDevice {
            device_id: 0,
            namespace: 1,
            class: DDENV_CLASS_GENERIC,
            class_tag: TEST_TAG,
            mmio_count: 0,
            irq_count: 0,
            non_isa_irq_count: 0,
            has_dma_scope: 0,
            mmio: [InvMmio { phys: 0, len: 0 }; INVENTORY_MAX_MMIO],
            irq_lines: [0; INVENTORY_MAX_IRQ],
            overflow: 0,
        };
        page.device_count = 1;
        page.authorities[0] = crate::inventory::InvAuthority {
            record_id: 0,
            grant_class: crate::syscall_abi::AUTHORITY_GRANT_VM_HOSTING as u8,
            _reserved: [0; 7],
        };
        page.authority_count = 1;

        page.dropped_authorities = 1;
        assert!(
            page
                .resolve(
                    crate::syscall_abi::DEVICE_NS_AUTHORITY as u8,
                    0,
                    DDENV_CLASS_AUTHORITY,
                    crate::syscall_abi::AUTHORITY_GRANT_VM_HOSTING as u16,
                )
                .is_none(),
            "truncated authority set fails closed"
        );
        assert!(
            page.resolve(1, 0, DDENV_CLASS_GENERIC, TEST_TAG).is_some(),
            "an intact device array still resolves"
        );
        page.dropped_devices = 1;
        assert!(
            page.resolve(1, 0, DDENV_CLASS_GENERIC, TEST_TAG).is_none(),
            "truncated device set fails closed"
        );
    }

    /// IRQ reconciliation pin: the claim installs one `Interrupt` cap per
    /// declared ISA source, so the page must publish all of them — a
    /// two-line device publishes both lines, and the resolved window
    /// length covers both installed caps.
    #[test]
    fn r24_8d_published_irq_set_matches_installed_set() {
        let mut tree = DeviceTree::<16>::new();
        let device = PlatformDevice::new(
            DeviceId::platform(DECLARED_DEVICE_NAMESPACE, 0),
            DeviceType::Generic(TEST_TAG),
            DeviceCapabilities::from_bits(DeviceCapabilities::INTERRUPT),
            InterruptSource::LegacyIsaLine { line: 11 },
        )
        .try_with_irq_source(InterruptSource::LegacyIsaLine { line: 11 })
        .expect("first ISA source")
        .try_with_irq_source(InterruptSource::LegacyIsaLine { line: 5 })
        .expect("second ISA source");
        // The record's own bound equals the page's bound — a third
        // declared source cannot be authored, so `irq_lines` can never
        // under-publish a legal record (the overflow bit is defensive).
        assert!(
            device
                .try_with_irq_source(InterruptSource::PciMsi {
                    bdf: PciBdf::new(0, 0, 4, 0).expect("valid bdf"),
                    message: 0,
                })
                .is_err(),
            "a third source exceeds MAX_IRQ_SOURCES"
        );
        tree.register_device(device).expect("tree accepts the record");
        let mut page = InventoryPage::new();
        fill_inventory_page(&mut page, &tree);
        assert_eq!(page.device_count, 1);
        let rec = &page.devices[0];
        assert_eq!(rec.irq_count, 2);
        assert_eq!(rec.irq_lines[..2], [11, 5]);
        assert_eq!(rec.non_isa_irq_count, 0);
        assert_eq!(rec.overflow, 0);
        match page.resolve(1, 0, DDENV_CLASS_GENERIC, TEST_TAG) {
            Some(ResolvedClaim::Device { window_len, .. }) => {
                // 0 MMIO + 2 IRQ + handle = 3 slots — both ISA singletons
                // are inside the claim window the kernel installs.
                assert_eq!(window_len, 3);
            }
            other => panic!("expected Device resolution, got {other:?}"),
        }
    }

    /// Bound-tie pin (the honest-reconciliation half of F-5): the page's
    /// per-record limits must always cover everything a tree record can
    /// declare, because the claim installs from the record — asserted
    /// here too so a drift in either constant trips a pin, not just the
    /// fill-site const asserts.
    #[test]
    fn r24_8d_page_bounds_cover_record_bounds() {
        assert!(MAX_IRQ_SOURCES <= INVENTORY_MAX_IRQ);
        assert!(MAX_MMIO_WINDOWS <= INVENTORY_MAX_MMIO);
        assert!(MAX_AUTHORITY_RECORDS <= INVENTORY_MAX_AUTHORITIES);
        assert_eq!(INVENTORY_VERSION, 2, "v2 carries the overflow fields");
        assert_eq!(core::mem::size_of::<InventoryPage>(), 24 + 16 * 88 + 8 * 16);
    }

    /// Source pins on the production fill/delegate: the loader's `fill`
    /// hands the whole job to the mounted pure core, and the core's
    /// capacity checks count drops — no silent `break` survives.
    #[test]
    fn r24_8d_fill_delegates_and_counts() {
        let fill_src = read_anchor(KERNEL_INVENTORY);
        assert!(
            fill_src.contains("inventory_fill::fill_inventory_page(page, &state.device_tree)"),
            "loader::inventory::fill must delegate to the pure fill core"
        );
        let core_src = read_anchor(KERNEL_FILL);
        assert!(
            core_src.contains("page.dropped_devices = page.dropped_devices.saturating_add(1)"),
            "a claimable record that does not fit must be counted"
        );
        assert!(
            core_src.contains("page.dropped_authorities = page.dropped_authorities.saturating_add(1)"),
            "a claimable authority that does not fit must be counted"
        );
        assert!(
            core_src.contains("entry.overflow |= INV_DEV_IRQ_TRUNCATED"),
            "per-record ISA overflow must flag the record"
        );
        let shared_src = read_anchor(SHARED_INVENTORY);
        assert!(
            shared_src.contains("pub const INVENTORY_VERSION: u32 = 2;")
                && shared_src.contains("dropped_devices")
                && shared_src.contains("dropped_authorities"),
            "the v2 header must carry the dropped-record counters"
        );
        // The claim-side counterpart (another lane's file — text pin
        // only): Interrupt caps are minted per declared ISA source,
        // so the page's bound must cover the record's full set.
        // 36.5: the slot gained the record-carried authored config
        // (`authored`), the per-source install shape is unchanged.
        let space_src = read_anchor(KERNEL_SPACE);
        assert!(
            space_src.contains("for source in resources.irq_sources()")
                && space_src.contains("ClaimSlot::Interrupt { line, authored }"),
            "the claim installs one Interrupt cap per declared ISA source"
        );
    }

    // ─── 25.10 deferral: post-program `IommuIrState` republication ─────
    //
    // The frozen tree's `ir` records were always `absent()` because
    // `apply_dmar_inventory` runs before `iommu::program`. The seam:
    // `DeviceTree::republish_unit_ir` writes a bounded overlay keyed by
    // `IommuUnitId`, and `iommu_unit()` shadows the record's `ir` with it
    // — append/update against the frozen tree, nothing un-frozen.

    use crate::platform::device_tree::{IommuIrState, IommuUnitId, IrAttachDeny};

    fn tree_with_unit() -> (DeviceTree<64>, IommuUnitId) {
        let mut tree = DeviceTree::<64>::new();
        let endpoint = crate::platform::iommu_wiring::FirmwareIommuScope {
            bus: 0,
            device: 4,
            function: 0,
            bus_scope: false,
        };
        let unit = crate::platform::iommu_wiring::FirmwareIommuUnit {
            segment: 0,
            include_all: false,
            scopes: &[endpoint],
        };
        crate::platform::iommu_wiring::join_iommu_inventory(&mut tree, &[unit])
            .expect("join authors the endpoint");
        let id = IommuUnitId::new(0);
        assert!(
            tree.iommu_unit(id).is_some(),
            "join registers the unit under (segment<<8)|0"
        );
        (tree, id)
    }

    /// Before any republish, the gate-facing read returns the authored
    /// absent record — the seam's default is fail-closed.
    #[test]
    fn r24_8d_republish_overlay_default_is_absent() {
        let _g = crate::HARNESS_TEST_LOCK.lock();
        crate::platform::device_tree::clear_republished_unit_ir();
        let (tree, id) = tree_with_unit();
        let unit = tree.iommu_unit(id).expect("unit registered");
        assert!(!unit.ir().is_enabled());
        assert_eq!(
            unit.ir().attach_verdict(0x0020),
            Err(IrAttachDeny::NotEnabled)
        );
    }

    /// Post-program republish shadows the frozen record: `iommu_unit`
    /// returns the realized IR state, the §5.1 verdict flips per-sid,
    /// and a second republish updates (not duplicates) the entry.
    #[test]
    fn r24_8d_republish_shadows_and_updates() {
        let _g = crate::HARNESS_TEST_LOCK.lock();
        crate::platform::device_tree::clear_republished_unit_ir();
        let (tree, id) = tree_with_unit();
        let sid = 0x0020u16; // vtd_source_id(bus 0, dev 4, fn 0)

        let ir = IommuIrState::enabled(&[sid]).expect("provisioned sid set");
        tree.republish_unit_ir(id, ir).expect("registered id publishes");
        let unit = tree.iommu_unit(id).expect("unit registered");
        assert!(unit.ir().is_enabled(), "shadowed read sees enabled");
        assert_eq!(unit.ir().attach_verdict(sid), Ok(()));
        assert_eq!(
            unit.ir().attach_verdict(0x0021),
            Err(IrAttachDeny::SourceIdNotProgrammed),
            "unprovisioned sids still deny"
        );

        // Update path: a later republish replaces the entry in place.
        let widened = IommuIrState::enabled(&[sid, 0x0021]).expect("wider provision");
        tree.republish_unit_ir(id, widened).expect("update publishes");
        assert_eq!(
            tree.iommu_unit(id).unwrap().ir().attach_verdict(0x0021),
            Ok(()),
            "republished state replaces the prior entry"
        );
        // The frozen record itself is untouched — republish is a shadow.
        let authored = tree
            .iommu_units()
            .find(|u| u.id() == id)
            .expect("registered");
        assert!(
            !authored.ir().is_enabled(),
            "the frozen record stays absent (nothing un-frozen)"
        );
        crate::platform::device_tree::clear_republished_unit_ir();
    }

    /// Republish validates against THIS tree's registered units — an id
    /// the tree never joined is a typed refusal, not a phantom record.
    #[test]
    fn r24_8d_republish_rejects_unknown_unit() {
        let _g = crate::HARNESS_TEST_LOCK.lock();
        crate::platform::device_tree::clear_republished_unit_ir();
        let (tree, _id) = tree_with_unit();
        let bogus = IommuUnitId::new(0xFF);
        assert!(
            tree.republish_unit_ir(bogus, IommuIrState::enabled(&[1]).unwrap())
                .is_err(),
            "unknown unit id refuses publication"
        );
        assert!(
            tree.iommu_unit(bogus).is_none(),
            "no phantom unit materializes"
        );
        crate::platform::device_tree::clear_republished_unit_ir();
    }

    /// A unit the program pass never enabled republishes as absent —
    /// the overlay mirrors the manager, never asserts more than it did.
    #[test]
    fn r24_8d_republish_of_absent_state_stays_absent() {
        let _g = crate::HARNESS_TEST_LOCK.lock();
        crate::platform::device_tree::clear_republished_unit_ir();
        let (tree, id) = tree_with_unit();
        tree.republish_unit_ir(id, IommuIrState::absent())
            .expect("absent republish is legal");
        assert!(!tree.iommu_unit(id).unwrap().ir().is_enabled());
        crate::platform::device_tree::clear_republished_unit_ir();
    }

    /// Source pins on the production wiring: the program epilogue calls
    /// the republish driver, the driver republishes each joined
    /// (register_base → unit-id) pair, and the program pass provisions
    /// declared-scope sids into the unit's IR record at enable time.
    #[test]
    fn r24_8d_republish_wiring_source_pins() {
        let iommu_src = read_anchor("kernel/src/iommu/mod.rs");
        assert!(
            iommu_src.contains("platform::wiring::republish_dmar_unit_ir()"),
            "iommu::program must republish realized IR state post-program"
        );
        assert!(
            iommu_src.contains("intel_encoding::vtd_source_id(")
                && iommu_src.contains("unit.ir.note_sid(sid)"),
            "the program pass provisions declared-scope sids for the gate"
        );
        let wiring_src = read_anchor("kernel/src/platform/wiring.rs");
        assert!(
            wiring_src.contains("JOINED_DMAR_UNITS")
                && wiring_src.contains("republish_unit_ir(id, ir)"),
            "the wiring driver must walk the join's base→id registry"
        );
    }

    // ─── 25.10 deferral: handoff `iommu_domain` attach-path stamping ────

    /// The attach path must stamp the materialized domain onto the
    /// registered entry for `bdf`, and the stamping helper must live in
    /// the handoff seam (not the syscall layer) so it is reachable the
    /// moment the hardware leg completes.
    #[test]
    fn r24_8d_attach_stamps_handoff_entry_source_pins() {
        let iommu_src = read_anchor("kernel/src/iommu/mod.rs");
        assert!(
            iommu_src.contains("crate::virtio::handoff::set_iommu_domain_for_bdf(bdf, domain)"),
            "attach_and_program_device must stamp the entry's iommu_domain"
        );
        let handoff_src = read_anchor("kernel/src/virtio/handoff.rs");
        assert!(
            handoff_src.contains("pub fn set_iommu_domain_for_bdf(bdf: Bdf, domain: IommuDomainId)"),
            "the bdf-keyed stamping seam must exist on the handoff table"
        );
        // Coherence audit (readers unchanged — they must keep consuming
        // the entry's stamped domain, not a recomputed one).
        let syscall_src = read_anchor("kernel/src/syscall/mod.rs");
        for site in [
            "and_then(|e| e.iommu_domain)",
            "let domain = match entry.iommu_domain {",
        ] {
            assert!(
                syscall_src.contains(site),
                "syscalls still read the stamped entry.iommu_domain: {site}"
            );
        }
    }

    // ─── 25.5 deferral: domain-scoped unmap epilogue flush ─────────────

    /// The SYS_VIRTIO_DMA_UNMAP epilogue must invalidate the unmapped
    /// domain's DID specifically (the 25.5 InvalidatePlan domain flush),
    /// not the domain-less global wrapper.
    #[test]
    fn r24_8d_unmap_epilogue_is_domain_scoped_source_pin() {
        let syscall_src = read_anchor("kernel/src/syscall/mod.rs");
        assert!(
            syscall_src.contains("crate::iommu::flush_iotlb_domain(domain)"),
            "the unmap epilogue must flush the unmapped domain's DID"
        );
        assert!(
            !syscall_src.contains("crate::iommu::flush_domain_iotlb()"),
            "the domain-less global wrapper is retired from the unmap path"
        );
        let iommu_src = read_anchor("kernel/src/iommu/mod.rs");
        assert!(
            iommu_src.contains("pub fn flush_iotlb_domain(domain: DmaDomainId)"),
            "the domain-scoped wrapper must exist next to the global one"
        );
    }
}
