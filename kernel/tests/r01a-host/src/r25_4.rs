//! Phase 25.4 — per-bus VT-d context-table model, scope-exact unit
//! selection, per-device backend resolution pins (R0.7 GAP-25-2,
//! GAP-25-6, GAP-25-7; rulings P25-R3, P25-R10, DQ-25-4).
//!
//! REAL behavioral coverage of the pure layer:
//! - `tables::IntelContextMap` is the per-bus context-table ownership
//!   record: one table page per covered bus, so `dev:fn` slots on two
//!   buses can never alias (GAP-25-2).
//! - `scope::resolve_covering` / `resolve_device_backend` are the
//!   production selection rules the kernel call sites delegate to:
//!   uncovered devices are refused (fail closed), an explicit scope
//!   claim outranks INCLUDE_ALL, two same-rank claims conflict, and a
//!   mixed DMAR+IVRS fabric resolves each device to its own vendor's
//!   backend (GAP-25-6, GAP-25-7).
//! - Source pins keep the kernel-side gluing honest: `mod.rs` resolves
//!   per-device unit→backend and allocates domain roots lazily;
//!   `intel_vtd.rs` programs the covering unit's per-bus context table
//!   with the cached `caps.aw`.

#[cfg(test)]
mod tests {
    use crate::intel_encoding::{agaw_width, aw_to_level, context_entry_offset};
    use crate::iommu_scope::{
        CoveringResolution, IommuBackendKind, IommuCoverage, UnitScope, resolve_covering,
        resolve_device_backend,
    };
    use crate::iommu_tables::IntelContextMap;
    use crate::mm::address::PhysAddr;
    use crate::pci::device::Bdf;
    use crate::source_pins::read_anchor;

    fn bdf(bus: u8, device: u8, function: u8) -> Bdf {
        Bdf {
            segment: 0,
            bus,
            device,
            function,
        }
    }

    fn intel_scope<'a>(segment: u16, include_all: bool, devices: &'a [Bdf]) -> UnitScope<'a> {
        UnitScope {
            backend: IommuBackendKind::IntelVtd,
            segment,
            include_all,
            devices,
            buses: &[],
        }
    }

    fn amd_scope<'a>(segment: u16, include_all: bool, devices: &'a [Bdf]) -> UnitScope<'a> {
        UnitScope {
            backend: IommuBackendKind::AmdVi,
            segment,
            include_all,
            devices,
            buses: &[],
        }
    }

    // ── GAP-25-2: per-bus context-table model ─────────────────────────

    /// Two buses carrying the same dev:fn get DISTINCT context tables —
    /// the shared single-page model that aliased them is gone.
    #[test]
    fn per_bus_context_tables_do_not_collide() {
        let mut map = IntelContextMap::new();
        let bus0_table = map.install(0, PhysAddr::new(0x1000));
        let bus3_table = map.install(3, PhysAddr::new(0x2000));
        assert_eq!(bus0_table.as_u64(), 0x1000);
        assert_eq!(bus3_table.as_u64(), 0x2000);

        // Same dev:fn on both buses: identical in-table slot, different
        // physical table — the collision the spec shape exists to kill.
        assert_eq!(context_entry_offset(0x1f, 0), context_entry_offset(0x1f, 0));
        assert_ne!(map.table(0), map.table(3));
        assert_eq!(map.table(0).unwrap().as_u64(), 0x1000);
        assert_eq!(map.table(3).unwrap().as_u64(), 0x2000);
        assert_eq!(map.allocated(), 2);

        let installed: heapless::Vec<(u8, u64), 4> = map
            .entries()
            .map(|(bus, table)| (bus, table.as_u64()))
            .collect();
        assert_eq!(installed.as_slice(), &[(0u8, 0x1000u64), (3u8, 0x2000u64)]);
    }

    /// Re-installing an existing bus keeps the original table (the lazy
    /// allocator must not leak or replace pages on a second request).
    #[test]
    fn context_table_install_is_idempotent() {
        let mut map = IntelContextMap::new();
        let first = map.install(7, PhysAddr::new(0x4000));
        let second = map.install(7, PhysAddr::new(0x9000));
        assert_eq!(first.as_u64(), 0x4000);
        assert_eq!(second.as_u64(), 0x4000, "existing table wins");
        assert_eq!(map.allocated(), 1);
    }

    /// The source shape pins the model: `intel_contexts` (plural, per-bus
    /// map) replaced the single shared `intel_context` page, and
    /// `write_blocked_root_table` takes the manager so it can allocate.
    #[test]
    fn per_bus_model_source_shape() {
        let tables = read_anchor("kernel/src/iommu/tables.rs");
        assert!(tables.contains("pub intel_contexts: IntelContextMap"));
        assert!(!tables.contains("pub intel_context:"));

        let vtd = read_anchor("kernel/src/iommu/intel_vtd.rs");
        assert!(vtd.contains("fn write_blocked_root_table("));
        assert!(vtd.contains("fn ensure_context_table("));
        assert!(vtd.contains("ensure_context_table(manager, unit_index, bus)"));
        // The old `(dev<<3|fn)` manual offset math is gone; the slot comes
        // from the encoder's context_entry_offset.
        assert!(vtd.contains("context_entry_offset(bdf.device, bdf.function)"));
        assert!(!vtd.contains("(bdf.device as usize) << 3"));
    }

    // ── GAP-25-6: scope-exact unit selection ──────────────────────────

    /// A device outside every scope is refused: no claim → Uncovered,
    /// and the backend resolver fails closed with it.
    #[test]
    fn uncovered_device_is_refused() {
        let scope = [bdf(0, 0x1f, 0)];
        let units = [intel_scope(0, false, &scope)];
        assert_eq!(
            resolve_covering(&units, bdf(0, 0x1f, 0)),
            CoveringResolution::Unit(0)
        );
        assert_eq!(
            resolve_covering(&units, bdf(0, 0x1e, 0)),
            CoveringResolution::Uncovered,
            "device outside the declared scope is never programmed"
        );
        assert_eq!(
            resolve_device_backend(&units, bdf(0, 0x1e, 0)),
            Err(CoveringResolution::Uncovered)
        );
    }

    /// `covers` (the production delegate): scoped membership and
    /// INCLUDE_ALL claim Known; same-segment non-member Unknown;
    /// cross-segment Missing — INCLUDE_ALL does not cross segments.
    #[test]
    fn covers_semantics_pinned() {
        let scope = [bdf(0, 0x1f, 0)];
        let scoped = intel_scope(0, false, &scope);
        assert_eq!(scoped.covers(bdf(0, 0x1f, 0)), IommuCoverage::Known);
        assert_eq!(scoped.covers(bdf(0, 0x1e, 0)), IommuCoverage::Unknown);
        assert_eq!(
            scoped.covers(Bdf {
                segment: 1,
                bus: 0,
                device: 0x1f,
                function: 0
            }),
            IommuCoverage::Missing
        );

        let wild = intel_scope(0, true, &[]);
        assert_eq!(wild.covers(bdf(0, 0x1e, 0)), IommuCoverage::Known);
        assert_eq!(
            wild.covers(Bdf {
                segment: 1,
                bus: 0,
                device: 0x1e,
                function: 0
            }),
            IommuCoverage::Missing
        );
    }

    /// An explicit scope claim outranks an INCLUDE_ALL claim on the same
    /// segment — VT-d semantics: wildcards cover only unclaimed devices.
    #[test]
    fn scoped_claim_outranks_include_all() {
        let scope = [bdf(0, 0x1f, 0)];
        let units = [intel_scope(0, true, &[]), intel_scope(0, false, &scope)];
        assert_eq!(
            resolve_covering(&units, bdf(0, 0x1f, 0)),
            CoveringResolution::Unit(1),
            "the scoped unit owns its listed device, not the wildcard"
        );
        // An unlisted device falls through to the wildcard claim.
        assert_eq!(
            resolve_covering(&units, bdf(0, 0x1e, 0)),
            CoveringResolution::Unit(0)
        );
    }

    /// Two same-rank claims on one device is conflicting authority —
    /// the both-tables/duplicate-scope posture fails closed either way.
    #[test]
    fn same_rank_claims_conflict() {
        let scope = [bdf(0, 0x1f, 0)];
        let two_scoped = [intel_scope(0, false, &scope), intel_scope(0, false, &scope)];
        assert_eq!(
            resolve_covering(&two_scoped, bdf(0, 0x1f, 0)),
            CoveringResolution::Conflicting
        );
        let two_wild = [intel_scope(0, true, &[]), intel_scope(0, true, &[])];
        assert_eq!(
            resolve_covering(&two_wild, bdf(0, 0x1e, 0)),
            CoveringResolution::Conflicting,
            "two INCLUDE_ALL units on one segment cannot both own a device"
        );
    }

    /// Selection source pin: the kernel resolves through
    /// `covering_unit_index` / `resolve_device_backend`, the three
    /// Intel-if-any pick sites are gone, and the domain-root allocator
    /// is backend-parameterized and lazy.
    #[test]
    fn selection_source_shape() {
        let modrs = read_anchor("kernel/src/iommu/mod.rs");
        for needle in [
            "fn covering_unit_index(",
            "fn device_backend(",
            "fn domain_table_backend(",
            "fn ensure_domain_root(",
            "ConflictingIommuCoverage",
            "resolve_covering",
            "resolve_device_backend",
        ] {
            assert!(modrs.contains(needle), "mod.rs missing {needle}");
        }
        assert!(
            !modrs.contains("fn allocate_domain_root("),
            "the Intel-if-any root pick is gone"
        );
        assert!(
            !modrs.contains("any(|unit| unit.backend == IommuBackendKind::IntelVtd)"),
            "no has_intel fold remains in backend selection"
        );

        let vtd = read_anchor("kernel/src/iommu/intel_vtd.rs");
        assert!(vtd.contains("manager.covering_unit_index(bdf)"));
        // The old segment-or-include-all first-match pick is gone.
        assert!(!vtd.contains("unit.segment != bdf.segment && !unit.include_all"));
    }

    // ── GAP-25-7 / P25-R10: per-device backend resolution ─────────────

    /// A mixed DMAR+IVRS fabric resolves each device to ITS vendor's
    /// backend — Intel-scope device → IntelVtd, AMD-scope device → AmdVi.
    #[test]
    fn mixed_table_resolves_per_device_backend() {
        let intel_scope_devices = [bdf(0, 0x1f, 0)];
        let amd_scope_devices = [bdf(2, 0, 0)];
        let units = [
            intel_scope(0, false, &intel_scope_devices),
            amd_scope(0, false, &amd_scope_devices),
        ];
        assert_eq!(
            resolve_device_backend(&units, bdf(0, 0x1f, 0)),
            Ok((0, IommuBackendKind::IntelVtd))
        );
        assert_eq!(
            resolve_device_backend(&units, bdf(2, 0, 0)),
            Ok((1, IommuBackendKind::AmdVi))
        );
        // A device neither scope declares is refused — fail closed.
        assert_eq!(
            resolve_device_backend(&units, bdf(5, 0, 0)),
            Err(CoveringResolution::Uncovered)
        );
    }

    /// An AMD-scope device resolves AmdVi even when an Intel INCLUDE_ALL
    /// unit would wildcard-claim it — explicit scope always wins.
    #[test]
    fn amd_scope_wins_over_intel_wildcard() {
        let amd_devices = [bdf(3, 0, 0)];
        let units = [intel_scope(0, true, &[]), amd_scope(0, false, &amd_devices)];
        assert_eq!(
            resolve_device_backend(&units, bdf(3, 0, 0)),
            Ok((1, IommuBackendKind::AmdVi))
        );
        assert_eq!(
            resolve_device_backend(&units, bdf(4, 0, 0)),
            Ok((0, IommuBackendKind::IntelVtd))
        );
    }

    /// The context/SLPT depth is the cached `caps.aw`: the encoder
    /// accepts aw=1 (QEMU's select_aw answer) and the walker depth +
    /// guest-width bound scale with it.
    #[test]
    fn aw_parameterized_depth_and_width() {
        assert_eq!(aw_to_level(1), 3, "aw=1 -> 3-level SLPT (39-bit)");
        assert_eq!(aw_to_level(2), 4, "aw=2 -> 4-level SLPT (48-bit)");
        assert_eq!(agaw_width(1), 39);
        assert_eq!(agaw_width(2), 48);
        assert_eq!(agaw_width(4), 66);

        let vtd = read_anchor("kernel/src/iommu/intel_vtd.rs");
        // The cached caps.aw flows into the context entry; the hardcoded
        // `| 2` AW write and the 48-bit-only IOVA ceiling are gone.
        assert!(vtd.contains("encode_context_entry(second_level_root.as_u64(), did, caps.aw)"));
        assert!(vtd.contains("caps.did_supported(did)"));
        assert!(vtd.contains("domain_intel_aw"));
        assert!(!vtd.contains("SLPT_48BIT_MASK"));
    }

    /// The selftest window sits inside the narrowest legal AW (aw=1 →
    /// 39-bit guest width) so map/unmap stays legal on QEMU.
    #[test]
    fn selftest_window_inside_narrowest_aw() {
        let domain = read_anchor("kernel/src/iommu/domain.rs");
        assert!(domain.contains("SELFTEST_IOVA_BASE: u64 = 0x0000_0040_0000_0000"));
        // 256 GiB + a 4-page window stays below 2^39.
        let base: u64 = crate::iommu_domain::SELFTEST_IOVA_BASE;
        let len: u64 = crate::iommu_domain::SELFTEST_IOVA_LEN;
        assert!(base >= 0x1_0000_0000, "above the low-4G device window");
        assert!(base + len <= 1u64 << agaw_width(1) as u64);
    }
}
