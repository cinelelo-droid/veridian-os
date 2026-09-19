//! Phase 25.13c — internal-audit minor fixes for the DMAR join and the
//! VT-d scope model (REVIEW-INTERNAL-PHASE25-2026-09-19: F-7, F-8, F-9).
//!
//! REAL behavioral coverage:
//! - F-7: `register_iommu`/`DeviceScope::specificity` — the canonical
//!   real-hardware DMAR (an INCLUDE_ALL DRHD beside scoped DRHDs, or a
//!   bus scope beside an endpoint on that bus) now JOINS: overlap across
//!   differing specificity is precedence, not collision. Resolution picks
//!   the most specific covering unit (scoped>wild, matching
//!   `iommu::scope`). Same-specificity overlap on two units is still
//!   rejected fail-closed.
//! - F-8: `iommu::scope` bus claims — a bridge (type-2) scope claims its
//!   whole secondary bus at Bus rank, below an exact entry and above
//!   INCLUDE_ALL; source pins keep the intel_vtd.rs classification honest
//!   (non-PCI scope kinds contribute no Bdf).
//! - F-9: `intel_caps::register_block_len` — the MMIO window sizing a
//!   (CAP, ECAP) pair requires; QEMU's pair fits page 0 (the regression
//!   was latent), conforming FRO/IRO placements need up to 5 pages.

#[cfg(test)]
mod tests {
    use crate::intel_caps::register_block_len;
    use crate::iommu_scope::{
        CoveringResolution, IommuBackendKind, IommuCoverage, ScopeClass, UnitScope,
        resolve_covering,
    };
    use crate::pci::device::Bdf;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::device_tree::{
        DeviceId, DeviceScope, DeviceTree, DeviceType, IommuUnitId, PlatformDevice,
    };
    use crate::platform::error::PlatformError;
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::platform::iommu_wiring::{
        DeviceProtection, FirmwareIommuScope, FirmwareIommuUnit, join_iommu_inventory,
        resolve_protection,
    };
    use crate::source_pins::read_anchor;

    fn pci(bus: u8, device: u8, function: u8) -> PciBdf {
        PciBdf::new(0, bus, device, function).expect("bdf")
    }

    fn endpoint(bus: u8, device: u8, function: u8) -> FirmwareIommuScope {
        FirmwareIommuScope {
            bus,
            device,
            function,
            bus_scope: false,
        }
    }

    fn bridge(bus: u8) -> FirmwareIommuScope {
        FirmwareIommuScope {
            bus,
            device: 0,
            function: 0,
            bus_scope: true,
        }
    }

    fn register_pci(tree: &mut DeviceTree<512>, dev: PciBdf) {
        tree.register_device(
            PlatformDevice::new(
                DeviceId::Pci(dev),
                DeviceType::Generic(0),
                DeviceCapabilities::from_bits(DeviceCapabilities::DMA),
                InterruptSource::PciMsi {
                    bdf: dev,
                    message: 0,
                },
            )
            .with_dma_scope(DeviceScope::exact(DeviceId::Pci(dev))),
        )
        .expect("device registers");
    }

    // ── F-7: DMAR join precedence (scoped>wild) ───────────────────────

    /// The canonical real-hardware DMAR — an INCLUDE_ALL DRHD plus a
    /// scoped DRHD — must join: the overlap is precedence (PciSegment ⊃
    /// Exact), not a collision. Before F-7 the whole join failed and no
    /// units entered the frozen inventory.
    #[test]
    fn include_all_plus_scoped_unit_joins_with_precedence() {
        let scoped = [endpoint(0, 0x1f, 0)];
        let units = [
            FirmwareIommuUnit {
                segment: 0,
                include_all: true,
                scopes: &[],
            },
            FirmwareIommuUnit {
                segment: 0,
                include_all: false,
                scopes: &scoped,
            },
        ];
        let mut tree = DeviceTree::<512>::new();
        join_iommu_inventory(&mut tree, &units).expect("canonical DMAR join must succeed");
        assert_eq!(tree.iommu_count(), 2);

        // The scoped unit owns its listed device; the include-all unit
        // owns the rest of the segment.
        let exact_dev = DeviceId::Pci(pci(0, 0x1f, 0)); // authored by the join
        assert_eq!(
            resolve_protection(&tree, &exact_dev),
            DeviceProtection::Covered(IommuUnitId::new(1)),
            "the exact scope's unit owns the shared device, not the wildcard"
        );
        let other_dev = DeviceId::Pci(pci(0, 0x1e, 0));
        register_pci(&mut tree, pci(0, 0x1e, 0));
        assert_eq!(
            resolve_protection(&tree, &other_dev),
            DeviceProtection::Covered(IommuUnitId::new(0)),
            "unlisted devices fall through to the include-all unit"
        );
    }

    /// A bus (bridge) scope sits between exact and wildcard: PciBus ⊃
    /// Exact on the same bus is precedence too — the endpoint's unit wins
    /// its device while the bus unit keeps the rest of the bus.
    #[test]
    fn bus_scope_plus_endpoint_scope_joins_with_precedence() {
        let scopes_a = [bridge(9)];
        let scopes_b = [endpoint(9, 4, 0)];
        let units = [
            FirmwareIommuUnit {
                segment: 0,
                include_all: false,
                scopes: &scopes_a,
            },
            FirmwareIommuUnit {
                segment: 0,
                include_all: false,
                scopes: &scopes_b,
            },
        ];
        let mut tree = DeviceTree::<512>::new();
        join_iommu_inventory(&mut tree, &units).expect("bus+endpoint join must succeed");

        // The join authored the endpoint record for 09:04.0.
        let on_bus_exact = DeviceId::Pci(pci(9, 4, 0));
        assert_eq!(
            resolve_protection(&tree, &on_bus_exact),
            DeviceProtection::Covered(IommuUnitId::new(1)),
            "Exact outranks PciBus on the shared device"
        );
        // The rest of bus 9 belongs to the bus-scope unit — not the
        // wildcard, and not blocked.
        let on_bus_other = DeviceId::Pci(pci(9, 5, 0));
        register_pci(&mut tree, pci(9, 5, 0));
        assert_eq!(
            resolve_protection(&tree, &on_bus_other),
            DeviceProtection::Covered(IommuUnitId::new(0))
        );
        // A device off the bus is uncovered — the PciBus scope is
        // bus-exact, and there is no wildcard unit.
        let off_bus = DeviceId::Pci(pci(10, 0, 0));
        register_pci(&mut tree, pci(10, 0, 0));
        assert_eq!(
            resolve_protection(&tree, &off_bus),
            DeviceProtection::Blocked
        );
    }

    /// Same-specificity overlap is still genuine ambiguity: two units
    /// claiming identical coverage collide fail-closed — segment-wide,
    /// bus-wide, or exact.
    #[test]
    fn same_specificity_overlap_still_rejected() {
        // Two INCLUDE_ALL units on one segment (PciSegment vs PciSegment).
        let units = [
            FirmwareIommuUnit {
                segment: 0,
                include_all: true,
                scopes: &[],
            },
            FirmwareIommuUnit {
                segment: 0,
                include_all: true,
                scopes: &[],
            },
        ];
        let mut tree = DeviceTree::<512>::new();
        assert_eq!(
            join_iommu_inventory(&mut tree, &units),
            Err(PlatformError::IommuScopeCollision),
            "two wildcard claims on one segment cannot both own it"
        );

        // Two bridge scopes on the same bus (PciBus vs PciBus).
        let scopes = [bridge(9)];
        let units = [
            FirmwareIommuUnit {
                segment: 0,
                include_all: false,
                scopes: &scopes,
            },
            FirmwareIommuUnit {
                segment: 0,
                include_all: false,
                scopes: &scopes,
            },
        ];
        let mut tree = DeviceTree::<512>::new();
        assert_eq!(
            join_iommu_inventory(&mut tree, &units),
            Err(PlatformError::IommuScopeCollision),
            "two bus scopes on one bus cannot both own it"
        );

        // Same endpoint named twice (Exact vs Exact) — the preexisting
        // r25_6 pin covers the same shape; here also via different
        // declaration order.
        let scopes_a = [endpoint(0x40, 0x12, 3), endpoint(0, 0x1f, 0)];
        let scopes_b = [endpoint(0, 0x1f, 0)];
        let units = [
            FirmwareIommuUnit {
                segment: 0,
                include_all: false,
                scopes: &scopes_a,
            },
            FirmwareIommuUnit {
                segment: 0,
                include_all: false,
                scopes: &scopes_b,
            },
        ];
        let mut tree = DeviceTree::<512>::new();
        assert_eq!(
            join_iommu_inventory(&mut tree, &units),
            Err(PlatformError::IommuScopeCollision),
            "a second Exact claim on 00:1f.0 is conflicting authority"
        );
    }

    /// Disjoint scopes still join freely — the relaxed rule only admits
    /// containment (different rank), never claimed-but-not-covered.
    #[test]
    fn disjoint_and_cross_segment_scopes_join() {
        let scopes_a = [endpoint(0x40, 0x12, 3)];
        let scopes_b = [endpoint(0x40, 0x12, 4), bridge(3)];
        let units = [
            FirmwareIommuUnit {
                segment: 0,
                include_all: false,
                scopes: &scopes_a,
            },
            FirmwareIommuUnit {
                segment: 0,
                include_all: false,
                scopes: &scopes_b,
            },
        ];
        let mut tree = DeviceTree::<512>::new();
        join_iommu_inventory(&mut tree, &units).expect("disjoint scopes join");
        assert_eq!(tree.iommu_count(), 2);

        // A bus scope on a DIFFERENT segment never collides either.
        let scopes_c = [bridge(3)]; // segment 1
        let units = [
            FirmwareIommuUnit {
                segment: 0,
                include_all: false,
                scopes: &scopes_a,
            },
            FirmwareIommuUnit {
                segment: 1,
                include_all: false,
                scopes: &scopes_c,
            },
        ];
        let mut tree = DeviceTree::<512>::new();
        join_iommu_inventory(&mut tree, &units).expect("cross-segment join");
    }

    /// `DeviceScope::specificity` pins the rank lattice the join and the
    /// resolver share — Exact > PciBus > PciSegment/PlatformNamespace.
    #[test]
    fn scope_specificity_lattice() {
        let exact = DeviceScope::exact(DeviceId::Pci(pci(0, 0x1f, 0)));
        assert_eq!(exact.specificity(), 2);
        assert_eq!(
            DeviceScope::pci_bus(0, 9).specificity(),
            1,
            "bus scope outranks the wildcard, loses to exact"
        );
        assert_eq!(DeviceScope::pci_segment(0).specificity(), 0);
        assert_eq!(DeviceScope::platform_namespace(1).specificity(), 0);
        // Containment ⇒ overlap at different ranks is legal; the deeper
        // scope answers coverage.
        assert!(DeviceScope::pci_segment(0).overlaps(exact));
        assert!(DeviceScope::pci_bus(0, 0).overlaps(exact));
    }

    /// A scope-of-three DMAR pin at join level: include-all + endpoint +
    /// bridge all coexist — the shape that must not fail the whole join.
    #[test]
    fn full_canonical_dmar_shape_joins() {
        let wild_scopes = [endpoint(0, 0x1f, 6)]; // include-all unit listing an exception
        let scoped = [endpoint(0, 0x1f, 0), endpoint(0x40, 0x12, 3)];
        let bridged = [bridge(9)];
        let units = [
            FirmwareIommuUnit {
                segment: 0,
                include_all: true,
                scopes: &wild_scopes,
            },
            FirmwareIommuUnit {
                segment: 0,
                include_all: false,
                scopes: &scoped,
            },
            FirmwareIommuUnit {
                segment: 0,
                include_all: false,
                scopes: &bridged,
            },
        ];
        let mut tree = DeviceTree::<512>::new();
        join_iommu_inventory(&mut tree, &units).expect("canonical shape joins");

        // The include-all unit's own endpoint entry still authors a record,
        // but coverage-wise its claim is wildcard-rank (PciSegment only —
        // explicit entries are not re-expressed), so 00:1f.6 keeps its
        // authored record yet resolves to the include-all unit either way.
        let listed = DeviceId::Pci(pci(0, 0x1f, 6));
        assert_eq!(
            resolve_protection(&tree, &listed),
            DeviceProtection::Covered(IommuUnitId::new(0))
        );
        // Scoped unit owns its endpoint; bridged unit owns bus 9.
        assert_eq!(
            resolve_protection(&tree, &DeviceId::Pci(pci(0x40, 0x12, 3))),
            DeviceProtection::Covered(IommuUnitId::new(1))
        );
        register_pci(&mut tree, pci(9, 2, 1));
        assert_eq!(
            resolve_protection(&tree, &DeviceId::Pci(pci(9, 2, 1))),
            DeviceProtection::Covered(IommuUnitId::new(2))
        );
    }

    // ── F-8: bridge scopes claim a bus; non-PCI scopes claim nothing ──

    fn bdf(bus: u8, device: u8, function: u8) -> Bdf {
        Bdf {
            segment: 0,
            bus,
            device,
            function,
        }
    }

    fn scoped_unit<'a>(devices: &'a [Bdf], buses: &'a [u8]) -> UnitScope<'a> {
        UnitScope {
            backend: IommuBackendKind::IntelVtd,
            segment: 0,
            include_all: false,
            devices,
            buses,
        }
    }

    /// A bridge (type-2) scope claims every requester on EVERY bus in
    /// its secondary..=subordinate range at Bus rank — M-1 (26.9
    /// corrective review): the DMAR record's `bus` is the bridge's
    /// parent bus, not coverage, so a resolved sub-hierarchy claims the
    /// whole range behind the bridge, one bus entry per covered bus.
    /// The parent bus itself is never claimed.
    #[test]
    fn bridge_scope_claims_subordinate_range() {
        // Bridge with secondary=9, subordinate=11 — a real range.
        let buses = [9u8, 10, 11];
        let unit = scoped_unit(&[], &buses);
        for bus in [9u8, 10, 11] {
            assert_eq!(
                unit.claim(bdf(bus, 0, 0)),
                Some(ScopeClass::Bus),
                "every requester on covered bus {bus} is a bus claim"
            );
            assert_eq!(unit.claim(bdf(bus, 0x1f, 7)), Some(ScopeClass::Bus));
            assert_eq!(unit.covers(bdf(bus, 4, 0)), IommuCoverage::Known);
        }
        // The bridge's parent bus (the DMAR start_bus) is NOT coverage.
        assert_eq!(unit.claim(bdf(8, 0, 0)), None);
        assert_eq!(unit.covers(bdf(8, 0, 0)), IommuCoverage::Unknown);
        assert_eq!(unit.covers(bdf(0, 0, 0)), IommuCoverage::Unknown);
        assert_eq!(
            unit.covers(Bdf {
                segment: 1,
                bus: 9,
                device: 0,
                function: 0
            }),
            IommuCoverage::Missing,
            "bus claims never cross segments"
        );
    }

    /// Resolution: Bus outranks Wild, loses to Scoped — the same
    /// precedence the inventory's `resolve_device_iommu` applies, so the
    /// two coverage models agree on ownership.
    #[test]
    fn bus_claim_rank_between_exact_and_wild() {
        let buses = [9u8];
        let wild = UnitScope {
            backend: IommuBackendKind::IntelVtd,
            segment: 0,
            include_all: true,
            devices: &[],
            buses: &[],
        };
        let bus_unit = scoped_unit(&[], &buses);
        let exact_devs = [bdf(9, 4, 0)];
        let exact = scoped_unit(&exact_devs, &[]);

        // Bus claim beats the wildcard for bridged devices.
        let units = [wild, bus_unit];
        assert_eq!(
            resolve_covering(&units, bdf(9, 7, 0)),
            CoveringResolution::Unit(1)
        );
        assert_eq!(
            resolve_covering(&units, bdf(8, 0, 0)),
            CoveringResolution::Unit(0),
            "unclaimed buses still fall to INCLUDE_ALL"
        );

        // An exact entry inside the bus's coverage wins that device.
        let units = [bus_unit, exact];
        assert_eq!(
            resolve_covering(&units, bdf(9, 4, 0)),
            CoveringResolution::Unit(1)
        );
        assert_eq!(
            resolve_covering(&units, bdf(9, 5, 0)),
            CoveringResolution::Unit(0)
        );
    }

    /// Two units bus-claiming the same bus remain conflicting authority —
    /// only cross-rank overlap is precedence.
    #[test]
    fn same_bus_claims_conflict() {
        let buses = [9u8];
        let units = [scoped_unit(&[], &buses), scoped_unit(&[], &buses)];
        assert_eq!(
            resolve_covering(&units, bdf(9, 4, 0)),
            CoveringResolution::Conflicting
        );
    }

    /// intel_vtd side — the classification pins: endpoint scopes mint a
    /// Bdf, bridge scopes resolve through the probed topology to the
    /// bridge's secondary..=subordinate range (`BridgeSubHierarchy`,
    /// M-1 — the record's start bus is the bridge's parent bus, never
    /// the claimed coverage), and every other scope kind mints NOTHING
    /// (a type-3 IOAPIC/HPET scope can never Scoped-claim a real PCI
    /// device at its bdf).
    #[test]
    fn dmar_scope_classification_source_shape() {
        let vtd = read_anchor("kernel/src/iommu/intel_vtd.rs");
        for needle in [
            "enum DmarScopeClaim",
            "fn dmar_scope_claim(",
            "DMAR_SCOPE_TYPE_ENDPOINT => DmarScopeClaim::Device",
            "DMAR_SCOPE_TYPE_BRIDGE => bridge_scope_claim(segment, scope, topology)",
            "BridgeSubHierarchy {",
            "device.base_header_type() != 0x01",
            "device.secondary_bus, device.subordinate_bus",
            "first: secondary",
            "last: subordinate",
            "_ => DmarScopeClaim::None",
            "unit.add_scope_bus(bus)",
            "unit.add_scope_device(bridge)",
        ] {
            assert!(vtd.contains(needle), "intel_vtd.rs missing {needle}");
        }
        // The parent-bus-as-coverage model must not return.
        assert!(
            !vtd.contains("DmarScopeClaim::Bus("),
            "a type-2 scope never claims its start bus — it is the bridge's parent bus"
        );
        assert!(
            !vtd.contains("fn scope_to_bdf"),
            "the every-scope-is-a-Bdf conversion is gone"
        );
        // The inventory side drops the same non-endpoint kinds, and a
        // type-2 scope under-claims to the bridge's Exact BDF there —
        // the wrong `PciBus{start_bus}` mint stays out.
        let wiring = read_anchor("kernel/src/platform/wiring.rs");
        assert!(wiring.contains("_ => return None"));
        assert!(wiring.contains("DMAR_SCOPE_TYPE_ENDPOINT | DMAR_SCOPE_TYPE_BRIDGE => false"));
        assert!(
            !wiring.contains("DMAR_SCOPE_TYPE_BRIDGE => true"),
            "sub-hierarchy scopes never mint PciBus{{start_bus}}"
        );
        let modrs = read_anchor("kernel/src/iommu/mod.rs");
        assert!(modrs.contains("pub scope_buses: Vec<u8, MAX_IOMMU_UNIT_SCOPES>"));
        assert!(modrs.contains("fn add_scope_bus("));
    }

    // ── F-9: capability-sized MMIO window ─────────────────────────────

    /// QEMU's emulated unit (cap=0x00d2008c22260206, ecap=0xf00f4a) keeps
    /// FRCD at 0x220 (one NFR record) and IVA/IOTLB at 0xf0 — inside page
    /// 0, which is why the single-page map never faulted on the rig.
    #[test]
    fn register_block_len_fits_qemu_in_one_page() {
        let cap = 0x00d2_008c_2226_0206u64;
        let ecap = 0x0000_0000_00f0_0f4au64;
        let len = register_block_len(cap, ecap);
        assert_eq!(len, 0x230, "FRO=0x22*16 + NFR=1*16; IVA block ends 0x100");
        assert!(len <= 4096, "QEMU's window fits page 0");
    }

    /// Conforming hardware can place the FRCD window at the top of the
    /// 10-bit FRO space: FRO=0x3ff → 0x3ff0; NFR records extend it past
    /// page 0. The map must cover the whole window — 4 pages for one
    /// record, 5 for NFR=255.
    #[test]
    fn register_block_len_covers_out_of_page_frcd() {
        // FRO=0x3ff at CAP[33:24]; NFR=0 encoded at CAP[47:40] → 1 record.
        let cap = (0x3ffu64 << 24) & !(0xffu64 << 40);
        let len = register_block_len(cap, 0);
        assert_eq!(len, 0x4000, "FRO*16 + 16 = 0x3ff0 + 0x10");
        assert!(len > 4096, "past the single-page window");

        // NFR=0xfe → 255 records → window ends at 0x4fe0 (5 pages). The
        // 0xff encoding (256 records) is outside `cap_nfr`'s u8 range —
        // that extractor's width is the encfix lane's audit region.
        let cap = (0x3ffu64 << 24) | (0xfeu64 << 40);
        assert_eq!(register_block_len(cap, 0), 0x4fe0);
    }

    /// The IVA/IOTLB pair follows ECAP.IRO*16 and ends at +16 — an IRO
    /// beyond the FRCD window's end drives the extent instead.
    #[test]
    fn register_block_len_covers_out_of_page_iotlb() {
        // IRO=0x200 → IVA at 0x2000, pair ends 0x2010; tiny FRO.
        let cap = 0x10u64 << 24; // FRO=0x10 → FRCD at 0x100, NFR=1 → 0x110
        let ecap = 0x200u64 << 8; // IRO=0x200
        assert_eq!(register_block_len(cap, ecap), 0x2010);
        assert!(register_block_len(cap, ecap) > 4096);
    }

    /// The VtdRegs window honors the computed length: `map` extends the
    /// mapping past page 0 and every capability-derived access is gated
    /// by `covers` — no out-of-window MMIO is reachable.
    #[test]
    fn vtd_regs_window_source_shape() {
        let vtd = read_anchor("kernel/src/iommu/intel_vtd.rs");
        for needle in [
            "fn extend_window(",
            "fn covers(&self, offset: u64, len: u64) -> bool",
            "super::intel_caps::register_block_len(cap, ecap)",
            "!regs.covers(caps.caps.iva_offset, 16)",
            "!regs.covers(frcd0, 16)",
            "!regs.covers(offset, 16)",
        ] {
            assert!(vtd.contains(needle), "intel_vtd.rs missing {needle}");
        }
    }
}
