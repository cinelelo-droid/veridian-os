//! Phase 27.6 (P27-R7 / DQ-27-5): the IRQ leg's authoring slice — the
//! DMAR→inventory join authors `LegacyIsaLine{gsi}` for every type-1
//! PCI endpoint scope from its ECAM-probed INTx dword (`0x3D` pin /
//! `0x3C` firmware-routed line), gated on pin != 0, line != 0 and
//! bindable (< `MAX_BINDABLE_IRQ_LINE`), and no collision with an
//! already-declared ISA singleton. Driver-side IRQ bind/completion is
//! deferred to the 27.5 lane — this step's evidence horizon is
//! "Interrupt cap minted + delivered in the domain's DDENV", which the
//! §2.2 claim path reaches automatically once the source is declared.
//!
//! Doability (the lane's check): the probe collector runs inside
//! `r02a1_observe_before_smp` within `run_phase11a_probe` — AFTER
//! `acpi::probe` (the MCFG is parsed, the VMM/direct-map are live) and
//! BEFORE `pci::probe`, which exercises the identical
//! `map_ecam_page` → volatile-read machinery three statements later.
//! Join-time ECAM reads are therefore legal; no post-probe amendment
//! point is needed. The unsafe volatile stays in `pci::ecam`; the
//! platform model consumes only the probed bytes.
//!
//! REAL behavioral coverage (production sources by `#[path]`):
//! - `apply_dmar_inventory_with_irq` — the exact helper
//!   `install_from_madt` calls — gate semantics per endpoint:
//!   authored / PinAbsent / LineAbsent / Unbindable / IsaCollision /
//!   Unprobed / AlreadyDeclared, journaled in DMAR order.
//! - `fill_inventory_page` → `InventoryPage::resolve` →
//!   `Ddenv::corroborate`: the enlarged-window publishing chain that
//!   delivers the Interrupt cap slot into the DDENV entry.
//! - Source pins: join-time ordering inside `run_phase11a_probe`,
//!   `read_intx_route`'s `0x3C`/`0x3D` decode, the `endpoint_irq`
//!   hints plumbing, the verdict journal, and the spec's claim-window
//!   audit disjointness.

#[cfg(test)]
mod tests {
    use crate::acpi::dmar::{
        DeviceScope as DmarDeviceScope, DeviceScopePath, DmarTable, Drhd, DMAR_SCOPE_TYPE_BRIDGE,
        DMAR_SCOPE_TYPE_ENDPOINT,
    };
    use crate::ddenv::{device_window_len, Ddenv, DDENV_CLASS_GENERIC, DDENV_SLOT_NONE};
    use crate::inventory::{InventoryPage, ResolvedClaim};
    use crate::inventory_fill::fill_inventory_page;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::device_tree::{DeviceId, DeviceTree, DeviceType, PlatformDevice};
    use crate::platform::interrupt::{InterruptSource, IrqPolarity, IrqTrigger, PciBdf};
    use crate::platform::iommu_wiring::{
        EndpointIrqProbe, EndpointIrqVerdict, MAX_IRQ_PROBES,
    };
    use crate::platform::wiring::{
        apply_dmar_inventory, apply_dmar_inventory_with_irq, DECLARED_TEST_DEVICE_IRQ,
    };
    use crate::source_pins::read_anchor;
    use crate::syscall_abi::CLAIM_ACCESS_EXCLUSIVE;

    const ECAM: &str = "kernel/src/pci/ecam.rs";
    const MAIN: &str = "kernel/src/main.rs";
    const WIRING: &str = "kernel/src/platform/wiring.rs";
    const INIT_LOADER: &str = "init/src/loader.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    // ── small builders (r25_7 idiom) ───────────────────────────────

    fn bdf(bus: u8, device: u8, function: u8) -> PciBdf {
        PciBdf::new(0, bus, device, function).expect("bdf")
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

    fn raw_bridge(bus: u8) -> DmarDeviceScope {
        DmarDeviceScope {
            scope_type: DMAR_SCOPE_TYPE_BRIDGE,
            enumeration_id: 0,
            bus,
            device: 0,
            function: 0,
            path: single_hop_path(0, 0),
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

    fn probe(bdf: PciBdf, pin: u8, line: u8) -> EndpointIrqProbe {
        EndpointIrqProbe { bdf, pin, line }
    }

    /// The production join path: one DRHD carrying `scopes`, ECAM
    /// probes supplied per endpoint BDF.
    fn join_with_probes(
        scopes: &[DmarDeviceScope],
        probes: &[EndpointIrqProbe],
    ) -> (
        DeviceTree<512>,
        heapless::Vec<(PciBdf, EndpointIrqVerdict), MAX_IRQ_PROBES>,
    ) {
        let mut tree = DeviceTree::<512>::new();
        let mut table = dmar_table();
        push_drhd(&mut table, scopes);
        let mut verdicts = heapless::Vec::new();
        apply_dmar_inventory_with_irq(&mut tree, &table, probes, &mut verdicts)
            .expect("join must succeed");
        (tree, verdicts)
    }

    fn irq_source_count(tree: &DeviceTree<512>, bdf: PciBdf) -> usize {
        tree.device(&DeviceId::Pci(bdf))
            .expect("record exists")
            .resources()
            .irq_sources()
            .count()
    }

    // ── Gate semantics ─────────────────────────────────────────────

    /// pin != 0 + routed bindable line + free ISA singleton →
    /// `Authored`: the record gains `LegacyIsaLine{gsi}` and the
    /// INTERRUPT capability bit.
    #[test]
    fn authored_when_all_gates_pass() {
        let vblk = bdf(0, 3, 0); // virtio-blk at 00:03.0
        let (tree, verdicts) =
            join_with_probes(&[raw_endpoint(0, 3, 0)], &[probe(vblk, 1, 16)]);
        assert_eq!(
            verdicts.as_slice(),
            &[(
                vblk,
                EndpointIrqVerdict::Authored {
                    gsi: 16,
                    trigger: IrqTrigger::Level,
                    polarity: IrqPolarity::ActiveLow,
                }
            )],
        );
        let dev = tree.device(&DeviceId::Pci(vblk)).expect("record exists");
        assert!(dev
            .resources()
            .irq_sources()
            .any(|s| s.source() == InterruptSource::LegacyIsaLine { line: 16 }));
        assert!(dev.capabilities().contains(DeviceCapabilities::INTERRUPT));
    }

    /// `0x3D` pin == 0 → refused: the device raises no INTx; nothing is
    /// authored and the verdict names it.
    #[test]
    fn pin_absent_refuses() {
        let e = bdf(0, 2, 0);
        let (tree, verdicts) = join_with_probes(&[raw_endpoint(0, 2, 0)], &[probe(e, 0, 16)]);
        assert_eq!(
            verdicts.as_slice(),
            &[(e, EndpointIrqVerdict::PinAbsent { line: 16 })],
        );
        assert_eq!(irq_source_count(&tree, e), 0);
    }

    /// pin != 0 but the firmware left `0x3C` == 0 → refused.
    #[test]
    fn unrouted_line_refuses() {
        let e = bdf(0, 2, 0);
        let (tree, verdicts) = join_with_probes(&[raw_endpoint(0, 2, 0)], &[probe(e, 1, 0)]);
        assert_eq!(
            verdicts.as_slice(),
            &[(e, EndpointIrqVerdict::LineAbsent { pin: 1 })],
        );
        assert_eq!(irq_source_count(&tree, e), 0);
    }

    /// An absent function's all-ones readback (pin/line = 0xFF) passes
    /// the pin!=0 gate — the bindability bound is what refuses it.
    #[test]
    fn unbindable_line_refuses() {
        let e = bdf(0, 4, 0);
        let (tree, verdicts) = join_with_probes(&[raw_endpoint(0, 4, 0)], &[probe(e, 0xff, 0xff)]);
        assert_eq!(
            verdicts.as_slice(),
            &[(e, EndpointIrqVerdict::Unbindable { line: 0xff })],
        );
        assert_eq!(irq_source_count(&tree, e), 0);
    }

    /// The probed line colliding with the declared fixture singleton
    /// (DECLARED_TEST_DEVICE_IRQ — relocated to GSI 5 in 32.2 /
    /// DQ-32-7(a)) → refused; shared-IRQ stays the §11 deferral.
    #[test]
    fn isa_collision_with_declared_singleton_refuses() {
        let declared = DECLARED_TEST_DEVICE_IRQ;
        let mut tree = DeviceTree::<512>::new();
        tree.register_device(
            PlatformDevice::new(
                DeviceId::platform(1, 0),
                DeviceType::Generic(0x10),
                DeviceCapabilities::from_bits(DeviceCapabilities::INTERRUPT),
                InterruptSource::LegacyIsaLine { line: declared },
            )
            .try_with_irq_source(InterruptSource::LegacyIsaLine { line: declared })
            .expect("declared source"),
        )
        .expect("fixture registers");
        let mut table = dmar_table();
        push_drhd(&mut table, &[raw_endpoint(0, 3, 0)]);
        let mut verdicts = heapless::Vec::new();
        apply_dmar_inventory_with_irq(
            &mut tree,
            &table,
            &[probe(bdf(0, 3, 0), 1, declared as u8)],
            &mut verdicts,
        )
        .expect("join must succeed");
        assert_eq!(
            verdicts.as_slice(),
            &[(bdf(0, 3, 0), EndpointIrqVerdict::IsaCollision { line: declared })],
        );
        assert_eq!(irq_source_count(&tree, bdf(0, 3, 0)), 0);
    }

    /// Two endpoints probed onto the same routed line: the first
    /// authors, the second refuses on the collision — an authored
    /// singleton counts as "already declared" like any other.
    #[test]
    fn second_endpoint_on_same_line_refuses() {
        let (tree, verdicts) = join_with_probes(
            &[raw_endpoint(0, 2, 0), raw_endpoint(0, 3, 0)],
            &[probe(bdf(0, 2, 0), 1, 18), probe(bdf(0, 3, 0), 1, 18)],
        );
        assert_eq!(
            verdicts.as_slice(),
            &[
                (
                    bdf(0, 2, 0),
                    EndpointIrqVerdict::Authored {
                        gsi: 18,
                        trigger: IrqTrigger::Level,
                        polarity: IrqPolarity::ActiveLow,
                    }
                ),
                (bdf(0, 3, 0), EndpointIrqVerdict::IsaCollision { line: 18 }),
            ],
        );
        assert_eq!(irq_source_count(&tree, bdf(0, 3, 0)), 0);
    }

    /// A repeated scope naming the same BDF is idempotent — the second
    /// evaluation verdicts `AlreadyDeclared` and authors nothing new.
    #[test]
    fn repeated_scope_is_idempotent() {
        let e = bdf(0, 3, 0);
        let (tree, verdicts) = join_with_probes(
            &[raw_endpoint(0, 3, 0), raw_endpoint(0, 3, 0)],
            &[probe(e, 1, 16)],
        );
        assert_eq!(
            verdicts.as_slice(),
            &[
                (
                    e,
                    EndpointIrqVerdict::Authored {
                        gsi: 16,
                        trigger: IrqTrigger::Level,
                        polarity: IrqPolarity::ActiveLow,
                    }
                ),
                (e, EndpointIrqVerdict::AlreadyDeclared { line: 16 }),
            ],
        );
        assert_eq!(irq_source_count(&tree, e), 1);
    }

    /// No probe reached the endpoint (no covering MCFG entry or an
    /// ECAM read error at the collector) → `Unprobed`, nothing
    /// authored — fail-closed, never fabricated.
    #[test]
    fn unprobed_endpoint_authors_nothing() {
        let e = bdf(0, 3, 0);
        let (tree, verdicts) = join_with_probes(&[raw_endpoint(0, 3, 0)], &[]);
        assert_eq!(
            verdicts.as_slice(),
            &[(e, EndpointIrqVerdict::Unprobed)],
        );
        assert_eq!(irq_source_count(&tree, e), 0);
    }

    /// A type-2 (bridge) scope is never evaluated — no verdict, no
    /// authored source (the join's endpoint IRQ pass is type-1 only).
    #[test]
    fn bridge_scope_is_not_evaluated() {
        let (tree, verdicts) = join_with_probes(&[raw_bridge(0)], &[probe(bdf(0, 0, 0), 1, 16)]);
        assert!(verdicts.is_empty());
        assert_eq!(irq_source_count(&tree, bdf(0, 0, 0)), 0);
    }

    /// The probe-free two-arg entry point (the join's pre-27.6
    /// signature) keeps authoring records exactly as before — every
    /// endpoint simply verdicts Unprobed internally.
    #[test]
    fn probe_free_join_unchanged() {
        let mut tree = DeviceTree::<512>::new();
        let mut table = dmar_table();
        push_drhd(&mut table, &[raw_endpoint(0, 3, 0)]);
        let (endpoints, _) = apply_dmar_inventory(&mut tree, &table).expect("join succeeds");
        assert_eq!(endpoints, 1);
        assert_eq!(irq_source_count(&tree, bdf(0, 3, 0)), 0);
    }

    // ── Delivery: authored source → published window → DDENV ───────

    /// The delivery chain end-to-end through the REAL modules the TCG
    /// leg observes: the authored `LegacyIsaLine` publishes into
    /// `irq_lines`, `resolve` reports the enlarged §2.2 window, and
    /// `Ddenv::corroborate` fills the entry — Interrupt@base,
    /// Authority(DEVICE_DMA)@base+1, handle@base+2 — for the vblk
    /// spec's base_slot 64.
    #[test]
    fn authored_line_delivers_interrupt_cap_into_ddenv() {
        let vblk = bdf(0, 3, 0);
        let (tree, _) = join_with_probes(&[raw_endpoint(0, 3, 0)], &[probe(vblk, 1, 16)]);

        let mut page = InventoryPage::new();
        fill_inventory_page(&mut page, &tree);
        // The claim-encoding BDF for 00:03.0 is 0x1800 — the spec's
        // declared record_id.
        let rec = page.devices[..page.device_count as usize]
            .iter()
            .find(|d| d.device_id == 0x1800)
            .expect("the endpoint record publishes");
        assert_eq!(rec.irq_count, 1);
        assert_eq!(rec.irq_lines[0], 16);
        assert_eq!(rec.non_isa_irq_count, 0, "the PciMsi primary is not an irq_source");
        assert_eq!(rec.has_dma_scope, 1);

        let resolved = page
            .resolve(0, 0x1800, DDENV_CLASS_GENERIC, 0x30)
            .expect("the spec's request resolves");
        let ResolvedClaim::Device { window_len, .. } = resolved else {
            panic!("device claim expected");
        };
        // §2.2 (33.3): 0 mmio pages + irq(1) + dma(1) + handle(1).
        assert_eq!(window_len, device_window_len(&[], 1, true));
        assert_eq!(window_len, 3);

        let mut env = Ddenv::new();
        env.corroborate(
            0,
            &page,
            resolved,
            0,
            0x1800,
            DDENV_CLASS_GENERIC,
            CLAIM_ACCESS_EXCLUSIVE as u8,
            64,
            1,
        );
        let entry = &env.devices[0];
        assert_eq!(entry.irq_count, 1);
        assert_eq!(entry.irq[0].line, 16);
        assert_eq!(entry.irq[0].cap_slot, 64, "Interrupt cap lands first");
        assert_eq!(entry.dma_authority_slot, 65);
        assert_eq!(entry.handle_slot, 66);
    }

    /// Without an authored line the window keeps the two-slot 26.2
    /// shape — the DDENV schema tolerates both (no assert loosening,
    /// just §2.2 arity).
    #[test]
    fn unprobed_window_keeps_two_slot_shape() {
        let (tree, _) = join_with_probes(&[raw_endpoint(0, 3, 0)], &[]);
        let mut page = InventoryPage::new();
        fill_inventory_page(&mut page, &tree);
        let resolved = page
            .resolve(0, 0x1800, DDENV_CLASS_GENERIC, 0x30)
            .expect("resolve");
        let ResolvedClaim::Device { window_len, .. } = resolved else {
            panic!("device claim expected");
        };
        assert_eq!(window_len, 2);
        let mut env = Ddenv::new();
        env.corroborate(
            0,
            &page,
            resolved,
            0,
            0x1800,
            DDENV_CLASS_GENERIC,
            CLAIM_ACCESS_EXCLUSIVE as u8,
            64,
            1,
        );
        let entry = &env.devices[0];
        assert_eq!(entry.irq_count, 0);
        assert_eq!(u64::from(entry.irq[0].cap_slot), DDENV_SLOT_NONE as u64);
        assert_eq!(entry.dma_authority_slot, 64);
        assert_eq!(entry.handle_slot, 65);
    }

    /// The enlarged-window audit: the claim-installed slots plus the
    /// driver's own DmaDomain (DOMAIN_DMA_EVIDENCE_SLOT = 73 — a fixed
    /// disjoint slot, never handle+1 which collided with the sync pair
    /// on the authored shape) stay disjoint from every other occupied
    /// child-cptr band — claims 32..34, the domain sync pair 71/72,
    /// DOMAIN_SERVICE + notifs 96..102, the choreo/sync slots, the LLM
    /// windows, the broker device slot, and the init-side
    /// anchors/staging/grant bands.
    #[test]
    fn enlarged_vblk_window_is_disjoint_from_everything() {
        // Grown shape (P33 per-page IoMem mint): blk's two windows
        // stage five pages 64..68, DMA auth@69, handle@70.
        let window: core::ops::RangeInclusive<u64> = 64..=70;
        let evidence = veridian_shared::slot_layout::DOMAIN_DMA_EVIDENCE_SLOT;
        let occupied: [(u64, u64, &str); 10] = [
            (0, 7, "domain bootstrap + agent scratch/EP slots"),
            (32, 35, "tcg_driver claim window"),
            (40, 43, "tcg_driver IRQ notif + 24.6b sync pair"),
            (71, 73, "vblk domain sync pair (child_i2d/child_d2i, relocated)"),
            (96, 103, "DOMAIN_SERVICE band + req/rsp/irq notifs"),
            (256, 260, "LLM worker TCB window"),
            (272, 276, "LLM worker start-notif window"),
            (288, 290, "LLM done notification"),
            (320, 322, "broker VirtioDevice slot"),
            (272, 275, "init-root service staging (272..274, root space)"),
        ];
        for s in window.clone() {
            for (lo, hi, name) in occupied.iter() {
                assert!(s < *lo || s >= *hi, "claim slot {s} collides with {name} [{lo},{hi})");
            }
        }
        // F-4: the evidence DmaDomain destination is disjoint from the
        // claim window and the whole occupied band — and is sourced
        // from the shared constant, not handle_slot + 1.
        for (lo, hi, name) in occupied.iter() {
            assert!(
                evidence < *lo || evidence >= *hi,
                "evidence slot {evidence} collides with {name} [{lo},{hi})"
            );
        }
        assert!(
            !window.contains(&evidence),
            "evidence slot {evidence} must sit outside the claim window"
        );
        let vblk = flat(&read_anchor("crates/virtio-blk-driver/src/main.rs"));
        let leg = &vblk[vblk.find("fndma_evidence_leg(").expect("dma_evidence_leg")..];
        let leg = &leg[..leg.find("fnirq_evidence_leg(").expect("irq leg")];
        assert!(
            leg.contains("letdest_slot=veridian_shared::slot_layout::DOMAIN_DMA_EVIDENCE_SLOT;")
                && !leg.contains("handle_slot+1") && !leg.contains("handle_slot + 1"),
            "dma_evidence_leg must source its destination from DOMAIN_DMA_EVIDENCE_SLOT"
        );
        // The init-side bands the task audit lists: anchors 416..,
        // staging 342..399, choreo 450.., grant 490 — all init-root or
        // disjoint child slots; assert the constants haven't drifted.
        let src = flat(&read_anchor(INIT_LOADER));
        for token in [
            "anchor_base:416",
            "stage_span:SlotSpan{base:342,limit:400,}",
            "endpoint_slot:272",
            "provider_tcb_slot:273",
            "client_endpoint_slot:274",
            "AGENT_MEM_GRANT_SLOT:u64=490",
        ] {
            // anchor/stage/grant tokens live in the spec/consts — the
            // grant const is in loader.rs head.
            if !src.contains(token) {
                panic!("loader spec/consts drifted: missing {token}");
            }
        }
    }

    // ── Source pins: the join-time doability + wiring contract ─────

    /// Doability evidence: inside `run_phase11a_probe` the
    /// `r02a1_observe_before_smp` call (which runs
    /// `r02bi1_freeze_topology` → `boot_resource_hints` →
    /// `collect_endpoint_irq_probes`) appears AFTER `acpi::probe` and
    /// BEFORE `pci::probe` — join-time ECAM reads are legal and no
    /// post-probe amendment point exists.
    #[test]
    fn join_time_probe_ordering_pin() {
        let src = read_anchor(MAIN);
        let probe_fn = &src[src.find("fn run_phase11a_probe(boot_info").expect("probe fn")
            ..];
        let acpi_probe = probe_fn.find("acpi::probe(boot_info)").expect("acpi::probe");
        let observe = probe_fn
            .find("r02a1_observe_before_smp(&tables)")
            .expect("observe-before-smp call");
        let pci_probe = probe_fn.find("pci::probe(&tables)").expect("pci::probe call");
        assert!(
            acpi_probe < observe && observe < pci_probe,
            "doability ordering broke: ECAM reads must run post-acpi/pre-pci"
        );
    }

    /// The hints plumbing: `boot_resource_hints` consumes the MCFG and
    /// feeds `endpoint_irq` into `install_from_madt`, which runs the
    /// `_with_probes` variant journaling `ENDPOINT_IRQ_VERDICTS` (+
    /// `ENDPOINT_MMIO_VERDICTS` — the 32.2 BAR sibling).
    #[test]
    fn hints_and_journal_wiring_pin() {
        let wiring = flat(&read_anchor(WIRING));
        for token in [
            "pubendpoint_irq:",
            "pubendpoint_bars:",
            "pubstaticENDPOINT_IRQ_VERDICTS:",
            "pubstaticENDPOINT_MMIO_VERDICTS:",
            "apply_dmar_inventory_with_probes(&mutstate.device_tree,dmar,&hints.endpoint_irq,&hints.endpoint_bars,isos.as_slice(),&mutverdicts,&mutmmio_verdicts,)",
            "author_endpoint_irqs(tree,endpoint_bdfs.as_slice(),probes,isos,verdicts)",
            "author_endpoint_bars(tree,endpoint_bdfs.as_slice(),bar_probes,mmio_verdicts)",
        ] {
            assert!(wiring.contains(token), "wiring.rs missing {token}");
        }
        let main = flat(&read_anchor(MAIN));
        for token in [
            "collect_endpoint_irq_probes(dmar.as_ref(),mcfg)",
            "r02bi1_freeze_topology(&topology,tables.dmar,tables.mcfg.as_ref())",
            "endpoint_irq,",
            "[P27-IRQ]probe{}pin={}line={}",
            "[P27-IRQ]authorbdfseg=",
        ] {
            assert!(main.contains(token), "main.rs missing {token}");
        }
    }

    /// `read_intx_route` decodes the `0x3C` dword into (pin, line) —
    /// pin from byte 1 (`0x3D`), line from byte 0 (`0x3C`), gated as
    /// raw probed bytes only.
    #[test]
    fn intx_route_decode_pin() {
        let src = flat(&read_anchor(ECAM));
        for token in [
            "pubfnread_intx_route(entry:&McfgEntry,bdf:Bdf)->Result<(u8,u8),PciError>",
            "read_config_u32(entry,bdf,0x3c)",
            "((dword>>8)&0xff)asu8,(dword&0xff)asu8",
        ] {
            assert!(src.contains(token), "ecam.rs missing {token}");
        }
    }

    /// The delivery marker: the loader names the delivered window so a
    /// TCG run quotes `irq=<line>@<slot>` — the authoring slice's
    /// contract-visible evidence.
    #[test]
    fn delivery_marker_pin() {
        let src = flat(&read_anchor(INIT_LOADER));
        for token in [
            "[loader]claimdeliveredgen=",
            "irq=",
            "tcg_print_u64(u64::from(entry.irq[k].cap_slot))",
        ] {
            assert!(src.contains(token), "loader.rs missing {token}");
        }
    }
}
