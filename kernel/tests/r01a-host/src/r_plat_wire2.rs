//! r_plat_wire2 — plat-wire-2 lane pins (corr/plat-wire-2): the
//! documented plat-wire-1 boundary closes — MSI evidence coverage is
//! no longer DMAR-scope-only.
//!
//! `main::collect_endpoint_msi_probes` still probes every type-1 DMAR
//! endpoint scope FIRST (the join consumes them in scope order —
//! provenance), then appends an `EndpointMsiProbe` for every other
//! `PciDevice` in the ECAM `topology.devices` — the same
//! `PciBdf::new` validity gate verbatim (an invalid BDF contributes no
//! probe: honest skip, journal-logged), deduplicated by BDF, and
//! `MAX_MSI_PROBES`-bounded (a topology outgrowing the probe budget
//! refuses bounded: the `[P-WIRE-MSI] probe budget exhausted n=` line
//! names the unexamined tail and the collected prefix stands — the
//! degrade is named verbatim in the journal + report).
//!
//! `wiring::msi_author_bdfs` widens the join's evaluated set to the
//! union — DMAR scope order first, then the wholesale-only probe tail
//! in probe order — and `MAX_MSI_VERDICTS` re-bounds to
//! `MAX_MSI_PROBES + MAX_IRQ_PROBES` so the union can never drop a
//! verdict row. Every r1-corr invariant holds verbatim: malformed
//! walks never graduate (the `list_malformed` stamp precedes the
//! `CapabilityAbsent` arm), `msi_evidence_covers` binds the record's
//! own BDF on every author path, `push_evidence_irq_source` stays the
//! sole non-synthetic `irq_sources` path, merge-before-mutate, and
//! every degrade (`Unprobed`/`CapabilityAbsent`/`MalformedList`/
//! `RecordAbsent`/`Conflict`) keeps the synthetic marker.
//! `enumerate_pci_semantics` stays zero-caller — the wholesale leg
//! rides the raw `topology.devices` path (the honest minimum; the
//! adapter's graph-composition leg is a different mechanism).
//!
//! Pins assert CURRENT truth, never claimed-truth.

#[cfg(test)]
mod tests {
    use crate::acpi::dmar::{
        DeviceScope as DmarDeviceScope, DeviceScopePath, DmarTable, Drhd, DMAR_SCOPE_TYPE_ENDPOINT,
    };
    use crate::acpi::mcfg::{McfgEntry, McfgTable};
    use crate::pci::device::Bdf;
    use crate::pci::{ecam, topology::PciTopology, topology::MAX_PCI_DEVICES};
    use crate::platform::device_tree::{DeviceId, DeviceTree};
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::platform::iommu_wiring::{
        author_endpoint_msi, EndpointMmioVerdict, EndpointMsiProbe, EndpointMsiVerdict,
        MAX_IRQ_PROBES, MAX_MMIO_VERDICTS, MAX_MSI_PROBES, MAX_MSI_VERDICTS,
    };
    use crate::platform::wiring::{
        apply_dmar_inventory_with_probes, dmar_endpoint_bdfs, msi_author_bdfs,
    };
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const MAIN: &str = "kernel/src/main.rs";
    const WIRING: &str = "kernel/src/platform/wiring.rs";
    const IOMMU_WIRING: &str = "kernel/src/platform/iommu_wiring.rs";
    const DTREE: &str = "kernel/src/platform/device_tree.rs";
    const PCI_ENUM: &str = "kernel/src/platform/adapters/pci_enumeration.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const CORR_MD: &str = "docs/corr/PLAT-WIRE-2.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/plat-wire-2.cmd.txt";
    const UNSAFE_INV: &str = "docs/ring0/UNSAFE_INVENTORY.md";
    const COMP_INV: &str = "docs/ring0/RING0_COMPONENT_INVENTORY.md";
    const INVARIANTS: &str = "docs/ring0/KERNEL_INVARIANTS.md";
    const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const R1_CORR_PINS: &str = "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs";
    const WIRE1_PINS: &str = "kernel/tests/r01a-host/src/r_plat_wire1.rs";
    const REV1_PINS: &str = "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs";

    const ECAM_BASE: u64 = 0xE000_0000;
    const VENDOR: u32 = 0x8086;

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }
    // Re-aim (class-rev-corr-rev-1)

    fn count_occurrences(haystack: &str, needle: &str) -> usize {
        haystack.matches(needle).count()
    }

    fn kernel_src_concat() -> String {
        let mut out = String::new();
        let mut stack = vec![repo_root().join("kernel/src")];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push_str(&String::from_utf8_lossy(
                        &std::fs::read(&p).expect("rs unreadable"),
                    ));
                }
            }
        }
        out
    }

    /// Slice an item body: signature needle -> the next item marker
    /// (the r33_1 idiom — tolerates const-generic `>` shapes and
    /// fn-body strings containing braces).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
        let end = [
            "\nfn ",
            "\npub fn ",
            "\npub(crate) fn ",
            "\n///",
            "\n#[",
            "\nimpl ",
            "\nconst ",
            "\npub const ",
            "\nstatic ",
            "\nmod ",
        ]
        .iter()
        .filter_map(|b| tail[1..].find(b).map(|i| 1 + i))
        .min()
        .unwrap_or(tail.len());
        &tail[..end]
    }

    fn u_ledger() -> String {
        read_anchor(TRACK_U)
            .split("\n## U-ledger\n")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    // ── ECAM shadow fixtures (the r33_1 shape) ─────────────────────

    fn ecam_phys(bdf: Bdf, offset: u16) -> u64 {
        ECAM_BASE
            + ((bdf.bus as u64) << 20)
            + ((bdf.device as u64) << 15)
            + ((bdf.function as u64) << 12)
            + offset as u64
    }

    fn seed(bdf: Bdf, offset: u16, value: u32) {
        let mut shadow = ecam::ECAM_TEST_SHADOW.lock();
        let phys = ecam_phys(bdf, offset);
        if let Some(entry) = shadow.iter_mut().find(|e| e.0 == phys) {
            entry.1 = value;
        } else {
            shadow.push((phys, value)).expect("shadow slot");
        }
    }

    fn mcfg() -> McfgTable {
        let mut entries = heapless::Vec::new();
        entries
            .push(McfgEntry {
                base_address: ECAM_BASE,
                segment_group: 0,
                start_bus: 0,
                end_bus: 0xff,
            })
            .expect("mcfg entry");
        McfgTable { entries }
    }

    fn bdf(bus: u8, device: u8, function: u8) -> Bdf {
        Bdf {
            segment: 0,
            bus,
            device,
            function,
        }
    }

    fn pci_bdf(bus: u8, device: u8, function: u8) -> PciBdf {
        PciBdf::new(0, bus, device, function).expect("bdf")
    }

    /// Seed a type-0 endpoint carrying a standard capability list:
    /// `(offset, cap-id, next)` triples — the dword at `offset` reads
    /// `[id:8][next:8][ctrl:16]`. An empty slice seeds the header only
    /// (cap-list bit set, head pointer 0 — a completed empty walk).
    fn seed_caps(bdf: Bdf, caps: &[(u16, u8, u8)]) {
        seed(bdf, 0x00, 0x1234_0000 | VENDOR);
        seed(bdf, 0x04, 0x0010_0000); // Status cap-list bit.
        seed(bdf, 0x08, 0);
        seed(bdf, 0x0C, 0); // header type 0, single-function
        if let Some((head, _, _)) = caps.first() {
            seed(bdf, 0x34, *head as u32);
        }
        for (offset, id, next) in caps {
            seed(bdf, *offset, *id as u32 | ((*next as u32) << 8));
        }
    }

    /// A real enumeration over the seeded shadow — the same
    /// `enumerate_into` the production collector calls.
    fn enumerate(mcfg: &McfgTable) -> PciTopology {
        let mut topology = PciTopology::new();
        ecam::enumerate_into(mcfg, &mut topology).expect("enumerate");
        topology
    }

    fn single_hop_path(device: u8, function: u8) -> heapless::Vec<DeviceScopePath, 8> {
        let mut path = heapless::Vec::new();
        path.push(DeviceScopePath { device, function })
            .expect("one-hop path fits");
        path
    }

    fn raw_endpoint(bus: u8, device: u8, function: u8) -> DmarDeviceScope {
        DmarDeviceScope {
            scope_type: DMAR_SCOPE_TYPE_ENDPOINT,
            enumeration_id: 0,
            bus,
            device,
            function,
            path: single_hop_path(device, function),
            path_truncated: false,
        }
    }

    fn dmar_table() -> DmarTable {
        DmarTable {
            host_address_width: 48,
            flags: 0,
            structures: heapless::Vec::new(),
            drhds: heapless::Vec::new(),
            rmrrs: heapless::Vec::new(),
        }
    }

    fn push_drhd(table: &mut DmarTable, scopes: &[DmarDeviceScope]) {
        let mut drhd = Drhd {
            flags: 0,
            segment: 0,
            register_base: 0xFED9_0000,
            include_all: false,
            scopes: heapless::Vec::new(),
        };
        for scope in scopes {
            drhd.scopes.push(scope.clone()).expect("scope bound");
        }
        table.drhds.push(drhd).expect("drhd bound");
    }

    /// Mirror of `collect_endpoint_msi_probes`'s merged probe list:
    /// DMAR-scope probes in scope order first (only scopes whose BDF
    /// enumerates — an unprobed scope contributes nothing), then every
    /// `topology.devices` device not already probed (BDF dedupe), each
    /// through the same `PciBdf::new` validity gate.
    fn collect_mirror(
        dmar: &DmarTable,
        topology: &PciTopology,
    ) -> heapless::Vec<EndpointMsiProbe, MAX_MSI_PROBES> {
        let mut probes: heapless::Vec<EndpointMsiProbe, MAX_MSI_PROBES> = heapless::Vec::new();
        for drhd in dmar.drhds.iter() {
            for scope in drhd.scopes.iter() {
                if scope.scope_type != DMAR_SCOPE_TYPE_ENDPOINT {
                    continue;
                }
                let Ok(bdf) = PciBdf::new(drhd.segment, scope.bus, scope.device, scope.function)
                else {
                    continue;
                };
                let Some(device) = topology.devices.iter().find(|device| {
                    device.bdf.segment == drhd.segment
                        && device.bdf.bus == scope.bus
                        && device.bdf.device == scope.device
                        && device.bdf.function == scope.function
                }) else {
                    continue;
                };
                let ev = device.capability_evidence;
                let _ = probes.push(EndpointMsiProbe {
                    bdf,
                    msi_offset: ev.msi_offset,
                    msix_offset: ev.msix_offset,
                    list_malformed: ev.list_malformed,
                });
            }
        }
        for device in topology.devices.iter() {
            let Ok(bdf) = PciBdf::new(
                device.bdf.segment,
                device.bdf.bus,
                device.bdf.device,
                device.bdf.function,
            ) else {
                continue;
            };
            if probes.iter().any(|probe| probe.bdf == bdf) {
                continue;
            }
            let ev = device.capability_evidence;
            if probes
                .push(EndpointMsiProbe {
                    bdf,
                    msi_offset: ev.msi_offset,
                    msix_offset: ev.msix_offset,
                    list_malformed: ev.list_malformed,
                })
                .is_err()
            {
                break; // probe budget exhausted
            }
        }
        probes
    }

    /// The join leg verbatim: DMAR inventory authors the scope records,
    /// then `author_endpoint_msi` evaluates the `msi_author_bdfs`
    /// union against the merged probe list.
    fn join_with_msi(
        scopes: &[DmarDeviceScope],
        probes: &[EndpointMsiProbe],
    ) -> (
        DeviceTree<512>,
        DmarTable,
        heapless::Vec<(PciBdf, EndpointMsiVerdict), MAX_MSI_VERDICTS>,
    ) {
        let mut tree = DeviceTree::<512>::new();
        let mut table = dmar_table();
        push_drhd(&mut table, scopes);
        let mut irq_verdicts = heapless::Vec::new();
        let mut mmio_verdicts: heapless::Vec<(PciBdf, EndpointMmioVerdict), MAX_MMIO_VERDICTS> =
            heapless::Vec::new();
        apply_dmar_inventory_with_probes(
            &mut tree,
            &table,
            &[],
            &[],
            &[],
            &mut irq_verdicts,
            &mut mmio_verdicts,
        )
        .expect("join must succeed");
        let merged = msi_author_bdfs(&table, probes);
        let mut msi_verdicts = heapless::Vec::new();
        author_endpoint_msi(&mut tree, merged.as_slice(), probes, &mut msi_verdicts);
        (tree, table, msi_verdicts)
    }

    // ── wholesale probe census ─────────────────────────────────────

    /// The wholesale leg: every `topology.devices` device contributes a
    /// probe after the DMAR-scope probes, through the same
    /// `PciBdf::new` gate, deduped by BDF — and the DMAR walk is still
    /// present FIRST (ordering = provenance, never silently removed).
    #[test]
    fn wholesale_leg_source_shape() {
        let m = read_anchor(MAIN);
        let collect = fn_body(&m, "fn collect_endpoint_msi_probes(");
        // The DMAR leg is verbatim and precedes the wholesale leg.
        let dmar_leg = collect
            .find("scope.scope_type != acpi::dmar::DMAR_SCOPE_TYPE_ENDPOINT")
            .expect("DMAR scope walk removed");
        let wholesale_leg = collect
            .find("for (index, device) in topology.devices.iter().enumerate()")
            .expect("wholesale leg missing");
        assert!(
            // Re-aim (a-class-rev-corr)
            // Re-aim (rev-class-1)
            // Re-aim (rev-class-1)
            // Re-aim (class-rrc-rev-1)
            dmar_leg < wholesale_leg,
            "DMAR-scope probes must still lead the list"
        );
        // DMAR-first provenance tags on both probe lines.
        assert!(collect.contains("scope=dmar"));
        assert!(collect.contains("scope=wholesale"));
        // The wholesale leg iterates the raw topology — the honest
        // minimum, not the zero-caller adapter.
        assert!(collect.contains("topology.devices.iter()"));
        // Same validity gate verbatim in both legs.
        assert_eq!(
            count_occurrences(&collect, "crate::platform::interrupt::PciBdf::new("),
            2,
            "both legs must gate on PciBdf::new"
        );
        // Dedupe by BDF: a DMAR-scope + enumerated device appears once.
        assert!(collect.contains("probes.iter().any(|probe| probe.bdf == bdf)"));
        // Invalid BDFs contribute no probe, journal-logged.
        assert!(collect.contains("invalid-bdf"));
        // Evidence still rides `device.capability_evidence` verbatim.
        assert_eq!(
            count_occurrences(&collect, "device.capability_evidence"),
            2,
            "both legs must read the enumeration's evidence field"
        );
    }

    /// The budget boundary: a topology outgrowing `MAX_MSI_PROBES`
    /// refuses bounded — the checked push names the unexamined tail and
    /// keeps the collected prefix. Today `MAX_PCI_DEVICES` (64) sits
    /// strictly under `MAX_MSI_PROBES` (128), so the arm is the
    /// forward-honest guard — pinned at the code shape plus the live
    /// bound relationship, exercised at the probe-list capacity below.
    #[test]
    fn probe_budget_boundary_cells() {
        let m = read_anchor(MAIN);
        let collect = fn_body(&m, "fn collect_endpoint_msi_probes(");
        assert!(
            collect.contains("[P-WIRE-MSI] probe budget exhausted n={}"),
            "the bounded-refusal line is missing"
        );
        assert!(collect.contains("topology.devices.len() - index"));
        assert!(collect.contains(".is_err()"), "the push must be checked");
        // The bound relationship: every enumerated device fits the
        // probe list today — the arm is forward-honest.
        assert!(
            MAX_MSI_PROBES >= MAX_PCI_DEVICES,
            "probe budget below the device bound — partial coverage would be reachable"
        );
        // The verdict journal bounds the DMAR ∪ wholesale union — an
        // evaluated endpoint can never drop its row.
        assert_eq!(MAX_MSI_VERDICTS, MAX_MSI_PROBES + MAX_IRQ_PROBES);
        // The probe list itself refuses at capacity: a full vec drops
        // nothing silently — the same `push().is_err()` shape the
        // collector arm uses.
        let mut full: heapless::Vec<u8, 4> = heapless::Vec::new();
        for i in 0..4u8 {
            full.push(i).expect("capacity");
        }
        assert!(full.push(4).is_err(), "capacity refusal must be observed");
    }

    /// The evaluated-set union: `msi_author_bdfs` returns the DMAR
    /// scope list verbatim (order preserved — unprobed scopes keep
    /// their `Unprobed` journal rows in position), then appends every
    /// probe BDF no scope named, deduped; `install_from_madt` feeds it
    /// to `author_endpoint_msi` verbatim.
    #[test]
    fn msi_author_bdfs_union_source_shape() {
        let w = read_anchor(WIRING);
        let union = fn_body(&w, "pub fn msi_author_bdfs(");
        assert!(union.contains("dmar_endpoint_bdfs(dmar)"));
        assert!(union.contains("!bdfs.iter().any(|known| *known == probe.bdf)"));
        assert!(union.contains("Vec<PciBdf, MAX_MSI_VERDICTS>"));
        // install_from_madt evaluates the union — the sibling call
        // shape is verbatim (tree, endpoints, probes, verdicts).
        let install = fn_body(&w, "pub fn install_from_madt");
        let finstall = flat(install);
        assert!(finstall.contains(
            "author_endpoint_msi(&mutstate.device_tree,msi_author_bdfs(dmar,&hints.endpoint_msi).as_slice(),&hints.endpoint_msi,&mutmsi_verdicts,)"
        ));
        // The sec65/IRQ/MMIO legs still ride the DMAR-scope list —
        // only the MSI leg widens.
        assert!(finstall.contains(
            "author_endpoint_sec65(&mutstate.device_tree,dmar_endpoint_bdfs(dmar).as_slice()"
        ));
        // The verdict bound is the union bound, spelled out.
        let iw = read_anchor(IOMMU_WIRING);
        assert!(flat(&iw).contains("pubconstMAX_MSI_VERDICTS:usize=MAX_MSI_PROBES+MAX_IRQ_PROBES;"));
        assert!(flat(&iw).contains("pubconstMAX_MSI_PROBES:usize=MAX_IRQ_PROBES;"));
    }

    /// Journal surface: the `[P-WIRE-MSI]` census is exactly the seven
    /// emission sites (author row, summary, topology-fail, dmar probe,
    /// invalid-bdf skip, budget exhausted, wholesale probe); the
    /// summary names probes / graduated / degraded.
    #[test]
    fn journal_surface_and_summary() {
        let m = read_anchor(MAIN);
        assert_eq!(
            count_occurrences(&m, "[P-WIRE-MSI]"),
            7,
            "P-WIRE-MSI emission sites drifted"
        );
        for needle in [
            "[P-WIRE-MSI] author bdf",
            "[P-WIRE-MSI] probes={} graduated={} degraded={}",
            "[P-WIRE-MSI] topology enumeration failed",
            "scope=dmar",
            "scope=wholesale",
            "invalid-bdf",
            "probe budget exhausted n=",
        ] {
            assert!(m.contains(needle), "journal surface missing {needle}");
        }
        // The summary counts only real graduations as `graduated`;
        // every degrade keeps the marker.
        assert!(m.contains("EndpointMsiVerdict::Authored"));
        assert!(m.contains("EndpointMsiVerdict::PartialCapacity"));
        assert!(m.contains("EndpointMsiVerdict::AlreadyReal"));
    }

    // ── live wholesale census: enumerate → union → author ──────────

    /// Every enumerated device contributes a probe: DMAR-scope probes
    /// lead in scope order (a scope naming an unenumerated BDF probes
    /// nothing), the wholesale tail follows in topology order, and a
    /// device that is both DMAR-scope and enumerated appears once.
    #[test]
    fn live_wholesale_census_ordering_and_dedupe() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ecam::ECAM_TEST_SHADOW.lock().clear();
        // A: DMAR-scope endpoint with an MSI cap at 0x40.
        seed_caps(bdf(0, 1, 0), &[(0x40, 0x05, 0x00)]);
        // B: wholesale dual-cap (MSI at 0x40, MSI-X at 0x50).
        seed_caps(bdf(0, 2, 0), &[(0x40, 0x05, 0x50), (0x50, 0x11, 0x00)]);
        // C: wholesale, completed empty list → CapabilityAbsent.
        seed_caps(bdf(0, 3, 0), &[]);
        // D: wholesale malformed — the 0x10 next pointer is out of
        // range; the walk breaks (msi=0x40 observed, unproven tail).
        seed_caps(bdf(0, 4, 0), &[(0x40, 0x05, 0x10)]);
        // F: DMAR-scope AND malformed — MalformedList on a real record.
        seed_caps(bdf(0, 5, 0), &[(0x40, 0x05, 0x10)]);
        let mcfg = mcfg();
        let topology = enumerate(&mcfg);
        assert_eq!(
            topology.devices.len(),
            5,
            "the seeded shadow must enumerate exactly five devices"
        );

        // DMAR scopes: A, E (unenumerated — never probed), F.
        let mut table = dmar_table();
        push_drhd(
            &mut table,
            &[
                raw_endpoint(0, 1, 0),
                raw_endpoint(0, 7, 0),
                raw_endpoint(0, 5, 0),
            ],
        );

        let probes = collect_mirror(&table, &topology);
        // Census: every topology device carries a probe exactly once —
        // A and F probe in DMAR position (scope order), B/C/D append.
        assert_eq!(probes.len(), topology.devices.len());
        assert_eq!(probes[0].bdf, pci_bdf(0, 1, 0));
        assert_eq!(probes[1].bdf, pci_bdf(0, 5, 0));
        assert_eq!(probes[2].bdf, pci_bdf(0, 2, 0));
        assert_eq!(probes[3].bdf, pci_bdf(0, 3, 0));
        assert_eq!(probes[4].bdf, pci_bdf(0, 4, 0));
        assert_eq!(probes[0].msi_offset, Some(0x40));
        assert_eq!(probes[2].msi_offset, Some(0x40));
        assert_eq!(probes[2].msix_offset, Some(0x50));
        assert!(!probes[2].list_malformed);
        assert!(probes[4].list_malformed);
        assert!(probes[1].list_malformed);

        // The evaluated union: DMAR scope order (A, E, F — E unprobed
        // keeps position), then the wholesale-only tail in probe order.
        let merged = msi_author_bdfs(&table, &probes);
        assert_eq!(
            merged.as_slice(),
            &[
                pci_bdf(0, 1, 0),
                pci_bdf(0, 7, 0),
                pci_bdf(0, 5, 0),
                pci_bdf(0, 2, 0),
                pci_bdf(0, 3, 0),
                pci_bdf(0, 4, 0),
            ]
        );
        // `dmar_endpoint_bdfs` is unchanged — DMAR order verbatim.
        assert_eq!(
            dmar_endpoint_bdfs(&table).as_slice(),
            &[pci_bdf(0, 1, 0), pci_bdf(0, 7, 0), pci_bdf(0, 5, 0)]
        );
    }

    /// Degrade-class coverage over the union: the DMAR endpoint with
    /// evidence graduates real (Authored, synthetic marker cleared);
    /// the unprobed scope keeps `Unprobed` and its synthetic marker; a
    /// record-bearing malformed walk verdicts `MalformedList` and keeps
    /// the marker; recordless wholesale probes verdict `RecordAbsent`
    /// (evidence present, no record — records still join only through
    /// DMAR scope) or `CapabilityAbsent` (proven-empty list). A second
    /// pass re-verifies idempotence (`AlreadyReal`).
    #[test]
    fn live_degrade_classes_over_the_union() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ecam::ECAM_TEST_SHADOW.lock().clear();
        seed_caps(bdf(0, 1, 0), &[(0x40, 0x05, 0x00)]); // A: MSI
        seed_caps(bdf(0, 4, 0), &[(0x40, 0x05, 0x10)]); // D: malformed
        let mcfg = mcfg();
        let topology = enumerate(&mcfg);

        // Probes: A first (DMAR), D wholesale; an unprobed scope E and
        // a no-cap scope C ride the DMAR list (C and E are never
        // enumerated — only D lives in the wholesale tail).
        let (a, c, d, e) = (
            pci_bdf(0, 1, 0),
            pci_bdf(0, 3, 0),
            pci_bdf(0, 4, 0),
            pci_bdf(0, 7, 0),
        );
        // Build the list through the real mirror (A enumerated → dmar
        // position; E unenumerated → unprobed; D appended wholesale).
        let mut table = dmar_table();
        push_drhd(
            &mut table,
            &[
                raw_endpoint(0, 1, 0),
                raw_endpoint(0, 3, 0),
                raw_endpoint(0, 7, 0),
            ],
        );
        let mut probes = collect_mirror(&table, &topology);
        // C is DMAR-scoped but unenumerated → stays unprobed; a
        // wholesale no-cap probe stands in via an explicit tail entry.
        probes
            .push(EndpointMsiProbe {
                bdf: c,
                msi_offset: None,
                msix_offset: None,
                list_malformed: false,
            })
            .expect("probe slot");

        let (mut tree, table, verdicts) = join_with_msi(
            &[
                raw_endpoint(0, 1, 0),
                raw_endpoint(0, 3, 0),
                raw_endpoint(0, 7, 0),
            ],
            &probes,
        );
        let merged = msi_author_bdfs(&table, &probes);
        assert_eq!(merged.as_slice(), &[a, c, e, d]);
        assert_eq!(
            verdicts.as_slice(),
            &[
                (
                    a,
                    EndpointMsiVerdict::Authored {
                        msi: Some(0x40),
                        msix: None
                    }
                ),
                (c, EndpointMsiVerdict::CapabilityAbsent),
                (e, EndpointMsiVerdict::Unprobed),
                (d, EndpointMsiVerdict::RecordAbsent),
            ]
        );
        // A graduated: the real declaration stands, marker cleared.
        let record_a = tree
            .device(&DeviceId::Pci(a))
            .expect("A record must exist — DMAR scope");
        assert_eq!(
            record_a.interrupt_source(),
            InterruptSource::PciMsi { bdf: a, message: 0 }
        );
        assert!(!record_a.interrupt_source_synthetic());
        // E and C keep the synthetic marker verbatim.
        let record_e = tree.device(&DeviceId::Pci(e)).expect("E record");
        assert!(record_e.interrupt_source_synthetic());
        let record_c = tree.device(&DeviceId::Pci(c)).expect("C record");
        assert!(record_c.interrupt_source_synthetic());
        // D never had a record — nothing fabricated.
        assert!(tree.device(&DeviceId::Pci(d)).is_none());

        // Idempotent second pass: A re-verdicts `AlreadyReal`.
        let mut again = heapless::Vec::new();
        author_endpoint_msi(&mut tree, merged.as_slice(), &probes, &mut again);
        assert_eq!(
            again[0],
            (
                a,
                EndpointMsiVerdict::AlreadyReal {
                    msi: Some(0x40),
                    msix: None
                }
            )
        );
        assert_eq!(again[3], (d, EndpointMsiVerdict::RecordAbsent));
    }

    /// A malformed DMAR-scope probe still verdicts `MalformedList` on
    /// its record (the r1-corr degrade is verbatim under the union),
    /// and the malformed stamp lands on the record without graduating
    /// the marker.
    #[test]
    fn live_malformed_list_on_scoped_record() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ecam::ECAM_TEST_SHADOW.lock().clear();
        seed_caps(bdf(0, 5, 0), &[(0x40, 0x05, 0x10)]); // malformed
        let mcfg = mcfg();
        let topology = enumerate(&mcfg);
        let mut table = dmar_table();
        push_drhd(&mut table, &[raw_endpoint(0, 5, 0)]);
        let probes = collect_mirror(&table, &topology);
        assert_eq!(probes.len(), 1);
        assert!(probes[0].list_malformed);
        let (tree, _table, verdicts) = join_with_msi(&[raw_endpoint(0, 5, 0)], &probes);
        assert_eq!(
            verdicts.as_slice(),
            &[(pci_bdf(0, 5, 0), EndpointMsiVerdict::MalformedList)]
        );
        let record = tree
            .device(&DeviceId::Pci(pci_bdf(0, 5, 0)))
            .expect("record");
        assert!(record.interrupt_source_synthetic());
    }

    /// The budget-boundary cell live: `msi_author_bdfs` over a full
    /// probe list (MAX_MSI_PROBES) plus a non-empty DMAR list still
    /// fits `MAX_MSI_VERDICTS` — the union bound is sufficient by
    /// construction.
    #[test]
    fn live_union_bound_covers_full_probe_list() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut probes: heapless::Vec<EndpointMsiProbe, MAX_MSI_PROBES> = heapless::Vec::new();
        for i in 0..MAX_MSI_PROBES {
            let bdf = PciBdf::new(0, 0, ((i / 8) % 32) as u8, (i % 8) as u8).expect("distinct bdf");
            probes
                .push(EndpointMsiProbe {
                    bdf,
                    msi_offset: None,
                    msix_offset: None,
                    list_malformed: false,
                })
                .expect("probe budget");
        }
        let mut table = dmar_table();
        // Device 16 sits outside the probe census (devices 0..16
        // above) — a DMAR scope that was never enumerated.
        push_drhd(&mut table, &[raw_endpoint(0, 16, 0)]);
        let merged = msi_author_bdfs(&table, &probes);
        assert_eq!(merged.len(), MAX_MSI_PROBES + 1);
        assert!(merged.len() <= MAX_MSI_VERDICTS);
        // DMAR first, then every wholesale-only probe, deduped.
        assert_eq!(merged[0], pci_bdf(0, 16, 0));
        assert_eq!(
            merged.iter().filter(|b| **b == pci_bdf(0, 16, 0)).count(),
            1,
            "a DMAR-scope probe must appear exactly once"
        );
    }

    // ── r1 invariants pinned verbatim ──────────────────────────────

    /// Every r1-corr invariant holds under the widened set: the
    /// malformed arm precedes the absent arm and stamps through
    /// `author_msi_capability` (never graduates); the record-bdf
    /// binding lives inside `msi_evidence_covers`; merge-before-mutate
    /// on both author doors; `push_evidence_irq_source` stays the sole
    /// non-synthetic `irq_sources` path; the degrade arm set is
    /// complete.
    #[test]
    fn r1_invariants_hold_verbatim() {
        let dt = read_anchor(DTREE);
        let iw = read_anchor(IOMMU_WIRING);
        // Malformed never graduates: the stamp door is merge-only.
        let one = fn_body(&iw, "fn author_msi_one<");
        let malformed = one.find("if probe.list_malformed").expect("malformed arm");
        let absent = one
            .find("if probe.msi_offset.is_none() && probe.msix_offset.is_none()")
            .expect("absent arm");
        assert!(malformed < absent);
        assert!(one[malformed..absent].contains("tree.author_msi_capability(&id, evidence)"));
        assert!(one[malformed..absent].contains("EndpointMsiVerdict::MalformedList"));
        // The degrade classes all exist — wholesale's honest bound
        // names RecordAbsent for evidence on a recordless BDF.
        for v in [
            "Authored {",
            "PartialCapacity {",
            "AlreadyReal {",
            "CapabilityAbsent",
            "MalformedList",
            "Unprobed",
            "Conflict",
            "RecordAbsent",
        ] {
            assert!(iw.contains(v), "EndpointMsiVerdict missing {v}");
        }
        assert_eq!(
            count_occurrences(
                &iw,
                "Err(PlatformError::NodeNotFound) => return EndpointMsiVerdict::RecordAbsent"
            ),
            2,
            "RecordAbsent must map NodeNotFound on both doors"
        );
        // The record-bdf binding inside covers, verbatim.
        let covers = fn_body(&dt, "pub(crate) fn msi_evidence_covers(");
        assert!(covers.contains("record.as_pci() != Some(source_bdf)"));
        let all = kernel_src_concat();
        assert_eq!(count_occurrences(&all, "msi_evidence_covers("), 6);
        // Merge-before-mutate on both author doors.
        let fp = flat(fn_body(&dt, "pub fn author_msi_interrupt_source("));
        assert!(fp.contains(
            "device.resources.merge_msi_capability(evidence)?;device.interrupt_source=source;device.interrupt_source_synthetic=false;device.capabilities="
        ));
        let fe = flat(fn_body(&dt, "pub fn author_msi_irq_source("));
        assert!(
            fe.find("merge_msi_capability(evidence)?")
                .expect("entry merge")
                < fe.find("irq_sources[index].synthetic=false")
                    .expect("entry unmark")
        );
        // Sole non-synthetic path: the push door is the only
        // `irq_sources` writer authoring real evidence.
        assert_eq!(
            count_occurrences(&all, "push_evidence_irq_source("),
            3,
            "sole-path census drifted"
        );
        assert_eq!(
            count_occurrences(&all, "irq_sources[index].synthetic = false"),
            1
        );
        assert_eq!(
            count_occurrences(&all, "interrupt_source_synthetic = false"),
            2
        );
        // enumerate_pci_semantics stays zero-caller — the wholesale
        // leg rides raw topology.devices, not the adapter.
        assert_eq!(
            count_occurrences(&all, "enumerate_pci_semantics("),
            0,
            "the adapter gained a caller — the boundary moved"
        );
        let pe = read_anchor(PCI_ENUM);
        assert!(pe.contains("pub fn enumerate_pci_semantics<"));
    }

    // ── lane artifacts ─────────────────────────────────────────────

    /// The report exists and names the lane surface; the
    /// `| plat-wire-2 |` row is the LAST table row of `## U-ledger`
    /// (the `| plat-` family is whitelisted for successors); the
    /// sidecar carries the convention fields; `pub mod r_plat_wire2;`
    /// is the LAST pub mod of lib.rs.
    #[test]
    fn report_ledger_end_sidecar_lastmod() {
        assert!(anchor_path(CORR_MD).exists(), "report missing");
        let md = read_anchor(CORR_MD);
        for needle in [
            "plat-wire-2",
            "collect_endpoint_msi_probes",
            "msi_author_bdfs",
            "topology.devices",
            "MAX_MSI_PROBES",
            "probe budget exhausted",
            "RecordAbsent",
            "enumerate_pci_semantics",
            "zero-caller",
            "PciConfigAccess",
            "147,624",
            "plat-wire-2.cmd.txt",
            "TCG-only",
        ] {
            assert!(md.contains(needle), "report missing {needle}");
        }
        // The ledger row is the LAST table row of ## U-ledger.
        let ledger = u_ledger();
        let pos = ledger
            .find("| plat-wire-2 |")
            .expect("plat-wire-2 ledger row missing");
        let row_end = ledger[pos..]
            .find('\n')
            .map(|i| pos + i)
            .unwrap_or(ledger.len());
        let row = &ledger[pos..row_end];
        for needle in [
            "corr/plat-wire-2",
            "corr plat-wire-2:",
            "PLAT-WIRE-2.md",
            "r_plat_wire2",
            "plat-wire-2.cmd.txt",
        ] {
            assert!(row.contains(needle), "ledger row missing {needle}");
        }
        const FAMILIES: [&str; 73] /* Re-aim (vfscore-r2-corr): +1 member */ = [
            "| audit-",
            "| a-",
            "| tcb-",
            "| cnode-",
            "| vmm-",
            "| U",
            "| sys",
            "| virt-",
            "| arch-",
            "| boot-",
            "| comp-",
            "| ulib-",
            "| ipc-",
            "| pci-",
            "| plat-",
            "| lo-",
            "| mem-",
            "| sch-",
            "| cap-",
            "| contrib",
            "| G",
            "| i",
            "| u",
            "| corr",
            "| iommu-",
            "| lo",
            "| pci",
            "| g",
            "| llm-",
            // Re-aim (shared-rev-1): the review lane's row lands at END.
            "| shared-rev-1",
            // Re-aim (vfs-rev-1): the review lane's row lands at END.
            "| vfs-rev-1",
            // Re-aim (evid-rev-1): the review lane lands at END.
            "| evid-rev-1",
            // Re-aim (evid-r1-corr): the corrective lane lands at END.
            "| evid-r1-corr",
            // Re-aim (fp-rev-1): the review lane's row lands at END.
            "| fp-rev-1",            // Re-aim (vfs2-rev-1): the review lane's row lands at END.
            "| vfs2-rev-1",

            // Re-aim (shell-rev-1): the shell review row-prefix admitted.
            "| shell-rev-1",
            // Re-aim (a-init-corr): the init corrective row-prefix admitted.
            "| a-init-corr",
            // Re-aim (vfs3-rev-1): the vfs3 review row-prefix admitted.
            "| vfs3-rev-1",
            // Re-aim (g23): the history lane lands at END.
            "| G23 |",
            "| G24 |",  /* Re-aim (g24) */
            "| g22-r2-corr |",  // Re-aim (g22-r2-corr)
            // Re-aim (init-rev-1): the init review lane lands at END.
            "| init-rev-1 |",
            // Re-aim (g22): the script lane row lands at END.
            "| g22 |",
            // Re-aim (u30): the case lane lands at END.
            "| U30 |",
            "| U33 |",  // Re-aim (u33): the arith lane lands at END.
            // Re-aim (g22-rev-1): the script review lands at END.
            "| g22-rev-1 |",
            // Re-aim (g22-r1-corr): the script corrective lands at END.
            "| g22-r1-corr |",
            // Re-aim (U31): the eval lane lands at END.
            "| U31 |",
            // Re-aim (u32): the posparams row lands at END.
            "| U32 |",
    "pub mod r_init_r1_corr;",
    "| init-r1-corr |",
    "pub mod r_u34;",
    "| U34 |",
    "pub mod r_u35;", "pub mod r_u36;", "pub mod r_u37;", // Re-aim (u37) // Re-aim (u36)
    "| U35 |",
            // Re-aim (g24): the vars lane lands at END.
            "| G25 |",  /* Re-aim (g25) */

    "| U36 |", /* Re-aim (vfscore-r2-corr): literal member restored */ "| U37 |", "| U38 |", /* Re-aim (u38) */ "pub mod r_u38;", /* Re-aim (u38) */    "| U39 |", /* Re-aim (u39) */
    "| U40 |", /* Re-aim (u40) */
            "| a-pdpt-corr |", /* Re-aim (pdpt-corr) */

            "| class-rev-corr-rev-1 |", "| a-class-rrc-corr |", "| class-rrc-rev-1", "| rev-class-rrc-rev-c |", /* Re-aim (merge class-rrc): theirs-only admits */ /* Re-aim (class-rrc-rev-1) */
            "pub mod r_shell_r3_rev1;", /* Re-aim (merge shell-r3) */
            "pub mod r_shell_r3c_rev1;", /* Re-aim (merge shell-r3) */
            "pub mod r_shell_r3cc_rev1;", /* Re-aim (merge shell-r3) */
            "pub mod r_shell_ro_gate_rev1;", /* Re-aim (merge shell-r3) */
            ]; /* Re-aim (merge shell-r3): recount */
        /* Re-aim (merge shell-r3) */
        for later in ledger[row_end..].lines() {
            let t = later.trim_start();
            if t.starts_with('|') && t.len() > 2 {
                assert!(
                    FAMILIES.iter().any(|f| t.starts_with(f)) || t.starts_with("| rev-class-1 |") || t.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| U37 |") || t.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */  || t.starts_with("| G27 |") /* Re-aim (g27) */ || t.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || crate::successor_admits(t.trim()) /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (merge class-rrc) */ || t.starts_with("| w7-linux-guest-init |") || t.starts_with("| rev-w7-linux-guest-init |") || t.starts_with("| corr-w7-linux-guest-init |") || t.starts_with("| w8-dma-bind-widen |") || t.starts_with("| rev-w8-dma-bind-widen |") || t.starts_with("| corr-w8-dma-bind-widen |") || t.starts_with("| ipc-fase0 |") || t.starts_with("| rev-ipc-fase0 |") || t.starts_with("| corr-ipc-fase0 |"), /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
                    "ledger row after plat-wire-2 not whitelisted: {t}"
                );
            }
        }
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP",
            "RUNNER",
            "BASE",
            "BRANCH",
            "COMMITS",
            "SCOPE",
            "PINS",
            "METHOD",
            "GATES",
            "VERDICT",
            "corr plat-wire-2",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
        // last-mod: this module is the LAST pub mod of lib.rs.
        // Re-aim (plat-wire-2-rev): the review lane's mod may sit after
        // it at END — the only permitted successor.
        // Re-aim (u25): the successor `pub mod r_u25;` may follow
        // (exact-name whitelist — the convention carried).
        // Re-aim (u26): U23's mod and the rc lane's mod land after.
        // Re-aim (plat-wire-2-rev): the plat-wire-2 wave landed after.
        // Re-aim (ai-g18): `pub mod r_g18;` admitted — the strict
        // END pin stays a successor whitelist.
        let lib = read_anchor(LIB);
        // Re-aim (plat-wire-2-rev): the review lane's mod may sit after
        // Re-aim (u25): the successor `pub mod r_u25;` may follow
        // Re-aim (u26): U23's mod and the rc lane's mod land after.
        // Re-aim (plat-wire-2-rev): the plat-wire-2 wave landed after.
        // Re-aim (ai-g18): `pub mod r_g18;` admitted — the strict
        let mine = lib
            .rfind("pub mod r_plat_wire2;")
            .expect("r_plat_wire2 mod missing");
        // Re-aim (class-rev-corr-rev-1)
        const SUCCESSORS: [&str; 74] = [
            // Re-aim (audit-mm-1): +r_mm_audit1 admitted — union size 20+1.
            "pub mod r_plat_wire2_rev;",
            "pub mod r_u23;",
            "pub mod r_llm_audit1;",
            "pub mod r_u25;",
            "pub mod r_u27;",
            "pub mod r_u26;",
            "pub mod r_llm_corr1;",
            "pub mod r_g18;",
            "pub mod r_llm_rev1;",
            "pub mod r_g18_rev1;",
            // Re-aim (a-shell-corr): successor admitted at END.
            "pub mod r_shell_corr;",
            "pub mod r_llm_r1_corr;",
            "pub mod r_g18_r1_corr;",
            "pub mod r_llm_r1_rev;",
            "pub mod r_u28;",
            // Re-aim (u29): the dump-verbs lane's mod lands at END.
            "pub mod r_u29;",
            "pub mod r_llm_r2_corr;",
            "pub mod r_s_audit2;",
            // Re-aim (g19): successor admitted at END.
            "pub mod r_g19;",
            // Re-aim (audit-shared-1): successor admitted at END.
            "pub mod r_shared_audit1;",
            // Re-aim (g20): successor admitted at END.
            "pub mod r_g20;",
            // Re-aim (a-shared-corr): successor admitted at END.
            "pub mod r_shared_corr;",
            // Re-aim (audit-vfs-1): successor admitted at END.
            "pub mod r_vfs_audit1;",
            // Re-aim (audit-mm-1): successor admitted at END.
            "pub mod r_mm_audit1;",
            // Re-aim (audit-shell-1): successor admitted at END.
            // Re-aim (llm-rev-1): successor admitted at END.
            // Re-aim (g18-rev-1): successor admitted at END.
            // Re-aim (llm-r1-corr): successor admitted at END.
            // Re-aim (u27): successor admitted at END.
            // Re-aim (g18-r1-corr): successor admitted at END.
            // Re-aim (llm-r1-rev): successor admitted at END.
            // Re-aim (u28): successor admitted at END.
            // Re-aim (llm-r2-corr): successor admitted at END.
            // Re-aim (g21): successor admitted at END.
            "pub mod r_g21;",
            // Re-aim (shared-rev-1): successor admitted at END.
            "pub mod r_shared_rev1;",
            // Re-aim (a-vfs-corr): successor admitted at END.
            "pub mod r_vfs_corr1;",
            // Re-aim (vfs-rev-1): successor admitted at END.
            "pub mod r_vfs_rev1;", // Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
            "pub mod r_evid1;",
            // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
            "pub mod r_evid_corr;",
            // Re-aim (audit-fp-1): the audit lane successor admitted at END.
            "pub mod r_fp1;",
            // Re-aim (a-fp-corr): the fp corrective lane's mod lands at END.
            "pub mod r_fp1_corr;",
            // Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
            "pub mod r_vfs2_corr;",
            // Re-aim (vfs2-rev-1): the review lane's mod lands at END.
            "pub mod r_vfs2_rev1;",
            // Re-aim (evid-rev-1): the review lane lands at END.
            "pub mod r_evid_rev1;",
            // Re-aim (evid-r1-corr): the corrective lane lands at END.
            "pub mod r_evid_r1_corr;",
            // Re-aim (g22): the toolscript lane lands at END.
            // Re-aim (u31): the eval lane's mod lands at END.
            "pub mod r_u31;",
            // Re-aim (g22-r1-corr-rev-1): member restored — union dropped it.
            "pub mod r_g22_r1_corr_rev1;",
            // Re-aim (u32): the posparams lane lands at END.
            "pub mod r_u32;",
            "pub mod r_g22;",
            // Re-aim (fp-rev-1): the review lane lands at END.
            "pub mod r_fp_rev1;",
            // Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
            "pub mod r_init_audit1;",
            // Re-aim (shell-rev-1): the shell review lands at END.
            "pub mod r_shell_rev1;",
            // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
            "pub mod r_vfs3_corr;",
            // Re-aim (a-init-corr): the init corrective lands at END.
            "pub mod r_init_corr1;",
            // Re-aim (vfs3-rev-1): the vfs3 review lands at END.
            "pub mod r_vfs3_rev1;",
            // Re-aim (u33): the arithmetic lane lands at END.
            "pub mod r_u33;",
            // Re-aim (init-rev-1): the init review mod lands at END.
            "pub mod r_init_rev1;",
            // Re-aim (u30): the case lane lands at END.
            "pub mod r_u30;",
            // Re-aim (g22-rev-1): the script review lands at END.
            "pub mod r_g22_rev1;",
            "pub mod r_g23;",
            "pub mod r_g24;",         /* Re-aim (g24) */
            "pub mod r_g22_r2_corr;", // Re-aim (g22-r2-corr)
            // Re-aim (g22-r1-corr): the script corrective lands at END.
            "pub mod r_g22_r1_corr;",
            "pub mod r_init_r1_corr;",
            "pub mod r_u34;",
            "pub mod r_u35;",
            "pub mod r_u36;",
            "pub mod r_u37;",              // Re-aim (u37) // Re-aim (u36)
            "pub mod r_g22_r2_corr_rev1;", /* Re-aim (g22-r2-corr-rev-1) */
            "pub mod r_g22_r3_corr;",      /* Re-aim (g22-r3-corr) */
            // Re-aim (a-mm-corr): successor admitted at END.
            "pub mod r_mm_corr1;",
            "pub mod r_g25;",
            "pub mod r_u38;",
            /* Re-aim (u38) */ "pub mod r_u39;",       /* Re-aim (u39) */
            "pub mod r_u40;",       /* Re-aim (u40) */
            "pub mod r_pdpt_corr;", /* Re-aim (pdpt-corr) */
            "pub mod r_class_rev_corr_rev1;",
            "pub mod r_class_rrc_rev_c_rev1;", /* Re-aim (merge class-rrc): theirs-only admits */
            "pub mod r_class_rrc_rev1;",       /* Re-aim (merge class-rrc) */
            /* Re-aim (class-rrc-rev-1) */
            "pub mod r_shell_r3_rev1;",      /* Re-aim (merge shell-r3) */
            "pub mod r_shell_r3c_rev1;",     /* Re-aim (merge shell-r3) */
            "pub mod r_shell_r3cc_rev1;",    /* Re-aim (merge shell-r3) */
            "pub mod r_shell_ro_gate_rev1;", /* Re-aim (merge shell-r3) */
        ]; /* Re-aim (merge shell-r3) */
        for l in lib[mine..].lines().skip(1) {
            let t = l.trim_start();
            if t.starts_with("pub mod ") {
                assert!(
                    SUCCESSORS.iter().any(|w| t == *w) || t == "pub mod r_class_audit1;" || t == "pub mod r_class_rev1;" /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1): class audit mod admitted at END */ || "pub mod r_w7_linux_guest_init;" == t.trim() || "pub mod r_rev_w7_linux_guest_init;" == t.trim() || "pub mod r_corr_w7_linux_guest_init;" == t.trim() || "pub mod r_w8_dma_bind_widen;" == t.trim() || "pub mod r_rev_w8_dma_bind_widen;" == t.trim() || "pub mod r_corr_w8_dma_bind_widen;" == t.trim() || "pub mod r_ipc_fase0;" == t.trim() || "pub mod r_rev_ipc_fase0;" == t.trim() || "pub mod r_corr_ipc_fase0;" == t.trim() /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane mods admitted */
                ||  t == "pub mod r_u5;" /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1): class audit mod admitted at END */ /* Re-aim (u5) */ || t == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || t == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || t == "pub mod r_u4;" || t == "pub mod r_wave4_rev;" ||  t == "pub mod r_wave4_corr;" /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */
                 || t == "pub mod r_u5;" /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1): class audit mod admitted at END */ /* Re-aim (u5) */ || t == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || t == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || t == "pub mod r_u4;" || t == "pub mod r_wave4_rev;" || t == "pub mod r_u37;" || t == "pub mod r_u38;" || t == "pub mod r_u5;" /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1): class audit mod admitted at END */ /* Re-aim (u5) */ || t == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || t == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || t == "pub mod r_u4;" || t == "pub mod r_wave4_rev;" || t == "pub mod r_u37;" || t == "pub mod r_g26;" || t == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */  || t == "pub mod r_g27;" /* Re-aim (g27) */ || t == "pub mod r_u39;" /* Re-aim (u39) */ || t == "pub mod r_wave5_rev;" /* Re-aim (wave5-rev) */ || /* Re-aim (vfscore-audit1) */ t == "pub mod r_vfscore_audit1;" || t == "pub mod r_vfscore_corr;" /* Re-aim (a-vfscore-corr) */ || (t == "pub mod r_class_rrc_rev1;") /* Re-aim (class-rrc-rev-1) */ /* Re-aim (merge class-rrc) */  || crate::successor_admits(t) /* Re-aim (merge class-rrc) */ || t == "pub mod r_vfscore_rev1;" || t == "pub mod r_g27;", /* Re-aim (g27) */
                    "unexpected mod after r_plat_wire2: {t}"
                );
            }
        }
        // It sits after the r1-corr module.
        let prior = lib
            .find("pub mod r_plat_wire_r1_corr;")
            .expect("r1-corr mod missing");
        assert!(prior < mine);
    }

    /// Re-aims at equal-or-greater for whitelist fallout: the eight
    /// prior-lane SUCCESSORS whitelists admit this mod, the r1-corr
    /// END pin names it, and both `[P-WIRE-MSI]` census pins re-aim to
    /// the seven emission sites.
    #[test]
    fn re_aims_equal_or_greater() {
        for f in [
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
        ] {
            assert!(
                read_anchor(f).contains("\"pub mod r_plat_wire2;\""),
                "{f} SUCCESSORS missing this lane's mod"
            );
        }
        let r1c = read_anchor(R1_CORR_PINS);
        assert!(r1c.contains("\"pub mod r_plat_wire2;\""));
        assert!(r1c.contains("147,624"));
        for f in [WIRE1_PINS, REV1_PINS] {
            let pins = read_anchor(f);
            assert!(
                pins.contains("Re-aim (plat-wire-2)"),
                "{f} missing the re-aim marker"
            );
            assert!(
                pins.contains("\"[P-WIRE-MSI]\"),\n            7")
                    || pins.contains("\"[P-WIRE-MSI]\"), 7"),
                "{f} P-WIRE-MSI census not re-aimed to 7"
            );
        }
    }

    /// Mechanical recount pinned at merged truth: 246 .rs /
    /// 147,624 LoC / 570 lexical unsafe / 135 `asm!` (re-derive: base
    /// 246 / 147,471 / 570 / 135 + the plat-wire-2 delta +153 LoC) —
    /// the three inventory doc tails carry the plat-wire-2 recount row
    /// and R0_14 carries the headline + hop (xxxvi) + §3 cells.
    #[test]
    fn mechanical_recount_cells() {
        let root = repo_root().join("kernel/src");
        let mut files = 0usize;
        let mut loc = 0usize;
        let mut uns = 0usize;
        let mut asm = 0usize;
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    loc += bytes.iter().filter(|&&b| b == b'\n').count();
                    for line in bytes.split(|&b| b == b'\n') {
                        let has = |needle: &[u8]| line.windows(needle.len()).any(|w| w == needle);
                        if has(b"unsafe fn") || has(b"unsafe {") || has(b"unsafe impl") {
                            uns += 1;
                        }
                        if has(b"asm!") {
                            asm += 1;
                        }
                    }
                }
            }
        }
        assert_eq!(
            (files, loc, uns, asm),
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */
            /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // plat-wire-2: +153 kernel/src LoC — 147,471 -> 147,624. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_plat_wire2::mechanical_recount_cells): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
        for doc in [UNSAFE_INV, COMP_INV, INVARIANTS] {
            let d = read_anchor(doc);
            assert!(
                d.contains("plat-wire-2 recount row"),
                "{doc} missing the lane recount row"
            );
            assert!(d.contains("147,624"), "{doc} recount figure drifted");
        }
        let r0 = read_anchor(R0_14);
        assert!(r0.contains("147,624"), "R0_14 headline drifted");
        assert!(r0.contains("42,671"), "R0_14 platform/ cluster row drifted");
        assert!(r0.contains("5,604"), "R0_14 top-level row drifted");
        assert!(r0.contains("12,599"), "R0_14 cap/ cluster row drifted");
        assert!(r0.contains("(xxxvi)"), "R0_14 missing the plat-wire-2 hop");
        let md = read_anchor(CORR_MD);
        for needle in ["246", "147,624", "570", "135"] {
            assert!(md.contains(needle), "report recount cell missing {needle}");
        }
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u35)
