//! Phase 36.5 (p36/5-intx): A-36-3 INTx trigger/polarity/destination
//! authoring — host pins.
//!
//! Behavioral half exercises the production authoring chain on the
//! synthetic DMAR fixture: `apply_dmar_inventory_with_probes` now takes
//! the MADT interrupt-source overrides (`isos`) and every authored
//! `LegacyIsaLine` verdict journals `{gsi, trigger, polarity}` — the
//! ISO's declared shape when one names the GSI (`Conforms` resolving
//! against the ISA default edge/high), the conforming PCI-INTx default
//! (level/low) when none does. The resolved `AuthoredIrqConfig` is
//! stamped onto the record's declared source, rides the claim-minted
//! `Interrupt` cap's upper `object_ref` dword (kernel-stamped only —
//! `mint`'s badge path preserves it verbatim and can never forge it),
//! and programs the RTE's trigger/polarity/destination at
//! `SYS_INTERRUPT_BIND` — the fixed masked/edge/high/physical-0 shape
//! stands where no authored record exists.
//!
//! Structural half pins the authoring plumbing (verdict shape, `isos`
//! threading, `author_irq_config`, `madt_iso_to_platform`), the cap
//! record encode/decode + badge mask, the `RteShape`/`configure_irq_shaped`
//! extension and the bind door's authored program + `rte=` marker, the
//! claim-plan `irq_config` consult, the vmm_smoke model's `pend`
//! (masked-level latch vs masked-edge drop — n-32-1 verbatim) and the
//! r36-5 runner/NOTES surfaces.

#[cfg(test)]
mod tests {
    use crate::acpi::dmar::{
        DeviceScope as DmarDeviceScope, DeviceScopePath, DmarTable, Drhd, DMAR_SCOPE_TYPE_ENDPOINT,
    };
    use crate::cap::capability::{CapRights, CapType, Capability, InterruptAuthored};
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::device_tree::{DeviceId, DeviceTree, DeviceType, PlatformDevice};
    use crate::platform::interrupt::{
        AuthoredIrqConfig, InterruptSource, IrqPolarity, IrqSourceOverride, IrqTrigger, PciBdf,
    };
    use crate::platform::iommu_wiring::{
        EndpointIrqProbe, EndpointIrqVerdict, MAX_IRQ_PROBES,
    };
    use crate::platform::wiring::apply_dmar_inventory_with_probes;
    use crate::source_pins::read_anchor;

    const IOMMU_WIRING: &str = "kernel/src/platform/iommu_wiring.rs";
    const WIRING: &str = "kernel/src/platform/wiring.rs";
    const CAPABILITY: &str = "kernel/src/cap/capability.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const IOAPIC: &str = "kernel/src/arch/x86_64/ioapic.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const MODEL_IOAPIC: &str = "vmm_smoke/src/pt/ioapic.rs";
    const PT_LEG: &str = "vmm_smoke/src/pt_leg.rs";
    const RUNNER: &str = "tools/run-r36-5-tcg.sh";
    const NOTES: &str = "kernel/logs/r36-k/NOTES.md";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    // ── small builders (r27_6/r32_2 idiom) ────────────────────────────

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

    fn iso(
        source_irq: u8,
        gsi: u32,
        polarity: IrqPolarity,
        trigger: IrqTrigger,
    ) -> IrqSourceOverride {
        IrqSourceOverride {
            bus: 0,
            source_irq,
            gsi,
            polarity,
            trigger,
        }
    }

    /// The production join path (36.5 shape): one DRHD carrying
    /// `scopes`, ECAM probes per endpoint BDF, `isos` the MADT
    /// override set the authoring pass consumes.
    fn join(
        scopes: &[DmarDeviceScope],
        probes: &[EndpointIrqProbe],
        isos: &[IrqSourceOverride],
    ) -> (
        DeviceTree<512>,
        heapless::Vec<(PciBdf, EndpointIrqVerdict), MAX_IRQ_PROBES>,
    ) {
        let mut tree = DeviceTree::<512>::new();
        let mut table = dmar_table();
        push_drhd(&mut table, scopes);
        let mut verdicts = heapless::Vec::new();
        let mut mmio_verdicts = heapless::Vec::new();
        apply_dmar_inventory_with_probes(
            &mut tree,
            &table,
            probes,
            &[],
            isos,
            &mut verdicts,
            &mut mmio_verdicts,
        )
        .expect("join must succeed");
        (tree, verdicts)
    }

    fn authored_config(tree: &DeviceTree<512>, bdf: PciBdf, line: u16) -> Option<AuthoredIrqConfig> {
        tree.device(&DeviceId::Pci(bdf))
            .expect("record exists")
            .resources()
            .irq_config(InterruptSource::LegacyIsaLine { line })
    }

    // ── Behavioral: verdict + record-carried config ─────────────────

    /// A-36-3 core: the MADT ISO naming the probed GSI wins — its
    /// declared level/low lands verbatim on the verdict AND the
    /// record's stamped config.
    #[test]
    fn iso_named_gsi_authors_declared_shape() {
        let e1000 = bdf(0, 2, 0);
        let (tree, verdicts) = join(
            &[raw_endpoint(0, 2, 0)],
            &[probe(e1000, 1, 11)],
            &[iso(11, 11, IrqPolarity::ActiveLow, IrqTrigger::Level)],
        );
        assert_eq!(
            verdicts.as_slice(),
            &[(
                e1000,
                EndpointIrqVerdict::Authored {
                    gsi: 11,
                    trigger: IrqTrigger::Level,
                    polarity: IrqPolarity::ActiveLow,
                }
            )],
        );
        assert_eq!(
            authored_config(&tree, e1000, 11),
            Some(AuthoredIrqConfig {
                dest: 0,
                polarity: IrqPolarity::ActiveLow,
                trigger: IrqTrigger::Level,
            })
        );
    }

    /// An edge/high ISO (the ISA-style shape) authors edge/high — the
    /// authored record is whatever the override declares, not the
    /// PCI-INTx default.
    #[test]
    fn iso_named_gsi_authors_edge_high() {
        let e = bdf(0, 4, 0);
        let (tree, verdicts) = join(
            &[raw_endpoint(0, 4, 0)],
            &[probe(e, 1, 7)],
            &[iso(7, 7, IrqPolarity::ActiveHigh, IrqTrigger::Edge)],
        );
        assert_eq!(
            verdicts.as_slice(),
            &[(
                e,
                EndpointIrqVerdict::Authored {
                    gsi: 7,
                    trigger: IrqTrigger::Edge,
                    polarity: IrqPolarity::ActiveHigh,
                }
            )],
        );
        assert_eq!(
            authored_config(&tree, e, 7),
            Some(AuthoredIrqConfig {
                dest: 0,
                polarity: IrqPolarity::ActiveHigh,
                trigger: IrqTrigger::Edge,
            })
        );
    }

    /// A `Conforms` ISO resolves against the ISA bus convention —
    /// edge/high — at authoring; the stored config never carries the
    /// firmware's deferral marker.
    #[test]
    fn iso_conforms_resolves_to_isa_default() {
        let e = bdf(0, 5, 0);
        let (tree, verdicts) = join(
            &[raw_endpoint(0, 5, 0)],
            &[probe(e, 1, 9)],
            &[iso(9, 9, IrqPolarity::Conforms, IrqTrigger::Conforms)],
        );
        assert_eq!(
            verdicts.as_slice(),
            &[(
                e,
                EndpointIrqVerdict::Authored {
                    gsi: 9,
                    trigger: IrqTrigger::Edge,
                    polarity: IrqPolarity::ActiveHigh,
                }
            )],
        );
        assert_eq!(
            authored_config(&tree, e, 9).map(|c| (c.trigger, c.polarity)),
            Some((IrqTrigger::Edge, IrqPolarity::ActiveHigh))
        );
    }

    /// No ISO names the GSI → the conforming default for an endpoint's
    /// INTx pin is the PCI contract: level-triggered, active-low.
    #[test]
    fn absent_iso_defaults_to_pci_intx() {
        let e = bdf(0, 2, 0);
        let (tree, verdicts) = join(&[raw_endpoint(0, 2, 0)], &[probe(e, 1, 11)], &[]);
        assert_eq!(
            verdicts.as_slice(),
            &[(
                e,
                EndpointIrqVerdict::Authored {
                    gsi: 11,
                    trigger: IrqTrigger::Level,
                    polarity: IrqPolarity::ActiveLow,
                }
            )],
        );
        assert_eq!(
            authored_config(&tree, e, 11).map(|c| (c.trigger, c.polarity, c.dest)),
            Some((IrqTrigger::Level, IrqPolarity::ActiveLow, 0))
        );
    }

    /// The override match is on `gsi` alone (the probed 0x3C line is
    /// the post-override GSI): an ISO naming a different GSI does not
    /// claim this line, even when its `source_irq` coincides.
    #[test]
    fn iso_match_is_gsi_not_source_irq() {
        let e = bdf(0, 2, 0);
        // ISO names source_irq 11 but routes to GSI 20 — the endpoint's
        // probed line 11 must NOT inherit it.
        let (tree, verdicts) = join(
            &[raw_endpoint(0, 2, 0)],
            &[probe(e, 1, 11)],
            &[iso(11, 20, IrqPolarity::ActiveHigh, IrqTrigger::Edge)],
        );
        assert_eq!(
            verdicts.as_slice(),
            &[(
                e,
                EndpointIrqVerdict::Authored {
                    gsi: 11,
                    trigger: IrqTrigger::Level,
                    polarity: IrqPolarity::ActiveLow,
                }
            )],
        );
        assert_eq!(
            authored_config(&tree, e, 11).map(|c| (c.trigger, c.polarity)),
            Some((IrqTrigger::Level, IrqPolarity::ActiveLow))
        );
    }

    /// `author_irq_config` is fail-closed: undeclared sources, `Conforms`
    /// values, and re-stamping a different shape all refuse; the identical
    /// re-stamp is the only idempotent arm.
    #[test]
    fn author_irq_config_gates() {
        let mut tree = DeviceTree::<512>::new();
        let id = DeviceId::platform(1, 0);
        tree.register_device(
            PlatformDevice::new(
                id,
                DeviceType::Generic(0x10),
                DeviceCapabilities::from_bits(DeviceCapabilities::INTERRUPT),
                InterruptSource::LegacyIsaLine { line: 5 },
            )
            .try_with_irq_source(InterruptSource::LegacyIsaLine { line: 5 })
            .expect("declared source"),
        )
        .expect("fixture registers");

        let level_low = AuthoredIrqConfig {
            dest: 0,
            polarity: IrqPolarity::ActiveLow,
            trigger: IrqTrigger::Level,
        };
        let edge_high = AuthoredIrqConfig {
            dest: 0,
            polarity: IrqPolarity::ActiveHigh,
            trigger: IrqTrigger::Edge,
        };

        // Undeclared source cannot carry a config.
        assert!(tree
            .author_irq_config(
                &id,
                InterruptSource::LegacyIsaLine { line: 99 },
                level_low
            )
            .is_err());
        // Conforms values are refused — the authoring pass resolves them.
        assert!(tree
            .author_irq_config(
                &id,
                InterruptSource::LegacyIsaLine { line: 5 },
                AuthoredIrqConfig {
                    dest: 0,
                    polarity: IrqPolarity::Conforms,
                    trigger: IrqTrigger::Level,
                }
            )
            .is_err());
        assert!(tree
            .author_irq_config(
                &id,
                InterruptSource::LegacyIsaLine { line: 5 },
                AuthoredIrqConfig {
                    dest: 0,
                    polarity: IrqPolarity::ActiveLow,
                    trigger: IrqTrigger::Conforms,
                }
            )
            .is_err());
        // First stamp + identical re-stamp succeed; a different shape refuses.
        assert!(tree
            .author_irq_config(&id, InterruptSource::LegacyIsaLine { line: 5 }, level_low)
            .is_ok());
        assert!(tree
            .author_irq_config(&id, InterruptSource::LegacyIsaLine { line: 5 }, level_low)
            .is_ok());
        assert!(tree
            .author_irq_config(&id, InterruptSource::LegacyIsaLine { line: 5 }, edge_high)
            .is_err());
        assert_eq!(
            tree.device(&id)
                .unwrap()
                .resources()
                .irq_config(InterruptSource::LegacyIsaLine { line: 5 }),
            Some(level_low)
        );
        // A device that doesn't exist fails the same way.
        assert!(tree
            .author_irq_config(
                &DeviceId::platform(1, 77),
                InterruptSource::LegacyIsaLine { line: 5 },
                level_low
            )
            .is_err());
    }

    // ── Behavioral: the cap-carried authored record ─────────────────

    /// `with_interrupt_authored`/`interrupt_authored` round-trip on an
    /// Interrupt singleton — the range decode (`interrupt_singleton_line`)
    /// reads only the low dword, so the authored bits never perturb it.
    #[test]
    fn cap_authored_record_roundtrips() {
        let singleton = |line: u16| {
            Capability::new(
                CapType::Interrupt,
                CapRights::ALL,
                ((line as u64) << 16) | line as u64,
            )
        };
        let authored = InterruptAuthored {
            dest: 0,
            level: true,
            active_low: true,
        };
        let cap = singleton(11).with_interrupt_authored(authored);
        assert_eq!(cap.interrupt_authored(), Some(authored));
        assert_eq!(cap.interrupt_singleton_line(), Some(11));
        assert_eq!(singleton(11).interrupt_authored(), None);
        // Non-Interrupt caps never carry the record.
        let other = Capability::new(CapType::IoPort, CapRights::ALL, 0x0001_0001)
            .with_interrupt_authored(authored);
        assert_eq!(other.interrupt_authored(), None);
        // The bare range cap (0xFF0000 — every line) carries nothing.
        let range = Capability::new(CapType::Interrupt, CapRights::ALL, 0x00FF_0000);
        assert_eq!(range.interrupt_authored(), None);
    }

    /// Delegation inherits the parent's authored record and the badge's
    /// upper bits are masked off — a mint can neither lose the record
    /// nor forge one.
    #[test]
    fn mint_inherits_authored_and_masks_badge_bits() {
        let authored = InterruptAuthored {
            dest: 0,
            level: true,
            active_low: true,
        };
        let parent = Capability::new(CapType::Interrupt, CapRights::ALL, (11 << 16) | 11)
            .with_interrupt_authored(authored);
        // Singleton sub-range mint (badge names the same line).
        let child = parent
            .mint(CapRights::ALL, (11 << 16) | 11)
            .expect("in-order sub-range");
        assert_eq!(child.interrupt_authored(), Some(authored));
        assert_eq!(child.interrupt_singleton_line(), Some(11));
        // A badge with garbage upper bits cannot forge or smear the
        // record — masked to the low dword, authored bits preserved.
        let forged = parent
            .mint(CapRights::ALL, ((0xDEAD_BEEFu64) << 32) | (11 << 16) | 11)
            .expect("sub-range is the badge's low dword");
        assert_eq!(forged.interrupt_authored(), Some(authored));
        assert_eq!(forged.object_ref >> 32, parent.object_ref >> 32);
        // A cap with NO authored record cannot gain one via mint.
        let bare = Capability::new(CapType::Interrupt, CapRights::ALL, (11 << 16) | 11);
        let forged2 = bare
            .mint(CapRights::ALL, ((1u64) << 33) | (11 << 16) | 11)
            .expect("sub-range is the badge's low dword");
        assert_eq!(forged2.interrupt_authored(), None);
    }

    // ── Structural pins ─────────────────────────────────────────────

    /// The verdict shape + the ISO-consumption plumbing in the authoring
    /// modules.
    #[test]
    fn authoring_shape_pins() {
        let iommu = flat(&read_anchor(IOMMU_WIRING));
        for token in [
            "pubenumEndpointIrqVerdict",
            "Authored{",
            "///TheauthoredGSI",
            "gsi:u16,",
            "trigger:IrqTrigger,",
            "polarity:IrqPolarity,",
            "isos:&[IrqSourceOverride]",
            "fnauthored_config_for(line:u16,isos:&[IrqSourceOverride])->AuthoredIrqConfig",
            "iso.gsi==u32::from(line)",
            "tree.author_irq_config(&id,InterruptSource::LegacyIsaLine{line},config)",
        ] {
            assert!(iommu.contains(token), "iommu_wiring.rs missing `{token}`");
        }
        let wiring = flat(&read_anchor(WIRING));
        for token in [
            "fnmadt_iso_to_platform(iso:&InterruptOverride)->IrqSourceOverride",
            "letmutisos:Vec<IrqSourceOverride,MAX_MADT_OVERRIDES>=Vec::new();",
            "isos.push(madt_iso_to_platform(iso))",
            "isos.as_slice(),",
        ] {
            assert!(wiring.contains(token), "wiring.rs missing `{token}`");
        }
    }

    /// The cap record: encode/decode helpers, the mask, and the mint
    /// inheritance (badge upper bits masked, authored bits preserved).
    #[test]
    fn cap_record_pins() {
        let cap = flat(&read_anchor(CAPABILITY));
        for token in [
            "pubstructInterruptAuthored{",
            "pubdest:u8,",
            "publevel:bool,",
            "pubactive_low:bool,",
            "constINTERRUPT_AUTHORED_MASK:u64=0xFFFF_FFFF_0000_0000;",
            "pubfnwith_interrupt_authored(mutself,authored:InterruptAuthored)->Self",
            "pubconstfninterrupt_authored(&self)->Option<InterruptAuthored>",
            "object_ref=(badge&!INTERRUPT_AUTHORED_MASK)|(self.object_ref&INTERRUPT_AUTHORED_MASK);",
        ] {
            assert!(cap.contains(token), "capability.rs missing `{token}`");
        }
        let space = flat(&read_anchor(SPACE));
        for token in [
            "Interrupt{",
            "authored:Option<AuthoredIrqConfig>,",
            "authored:resources.irq_config(source.source()),",
            "cap.with_interrupt_authored(InterruptAuthored{",
            "level:matches!(config.trigger,IrqTrigger::Level),",
            "active_low:matches!(config.polarity,IrqPolarity::ActiveLow),",
        ] {
            assert!(space.contains(token), "space.rs missing `{token}`");
        }
    }

    /// The bind door consumes the authored record via
    /// `configure_irq_shaped`; the fixed path stays the no-record arm.
    #[test]
    fn rte_shape_and_bind_door_pins() {
        let ioapic = flat(&read_anchor(IOAPIC));
        for token in [
            "pubstructRteShape{",
            "pubdest:u8,",
            "publevel:bool,",
            "pubactive_low:bool,",
            "pubconstfnfixed(dest:u8)->Self",
            "pubfnconfigure_irq_shaped(",
            "configure_irq_shaped(irq,vector,masked,RteShape::fixed(dest_apic_id))",
            "lettrigger_bit=ifshape.level{1<<15}else{0};",
            "letpolarity_bit=ifshape.active_low{1<<13}else{0};",
        ] {
            assert!(ioapic.contains(token), "ioapic.rs missing `{token}`");
        }
        let syscall = flat(&read_anchor(SYSCALL));
        for token in [
            "interrupt_cap.interrupt_authored()",
            "crate::arch::x86_64::ioapic::RteShape{",
            "crate::arch::x86_64::ioapic::configure_irq_shaped(",
            "rte=authored(dest={},level={},low={})",
            "rte=fixed",
        ] {
            assert!(syscall.contains(token), "syscall/mod.rs missing `{token}`");
        }
    }

    /// The vmm_smoke model consumes authored-trigger semantics: `pend`
    /// latches a masked level assert, a masked edge assert drops, and
    /// the pt leg's evidence markers name both arms verbatim.
    #[test]
    fn vmm_model_and_runner_pins() {
        let model = flat(&read_anchor(MODEL_IOAPIC));
        for token in [
            "pend:u32,",
            "self.pend|=1<<pin;",
            "self.pend&=!(1<<pin);",
            "pubfnpending(&self)->u32",
        ] {
            assert!(model.contains(token), "pt/ioapic.rs missing `{token}`");
        }
        let leg = read_anchor(PT_LEG);
        for token in [
            "[vmm_smoke] pt ioapic authored masked-level pended pend=",
            "[vmm_smoke] pt ioapic authored masked-level delivered pend=",
            "[vmm_smoke] pt ioapic authored masked-edge dropped pend=",
            "[vmm_smoke] pt ioapic authored edge re-assert injected",
        ] {
            assert!(leg.contains(token), "pt_leg.rs missing `{token}`");
        }
        let runner = read_anchor(RUNNER);
        for token in [
            "pt ioapic authored masked-level pended",
            "pt ioapic authored masked-level delivered",
            "pt ioapic authored masked-edge dropped",
            "pt ioapic authored edge re-assert injected",
            "[P36-ISO] overrides=",
            "[P27-IRQ] author bdf",
        ] {
            assert!(runner.contains(token), "run-r36-5-tcg.sh missing `{token}`");
        }
        let notes = read_anchor(NOTES);
        for token in ["n-32-1", "n-32-2", "36.5", "A-36-3"] {
            assert!(notes.contains(token), "r36-k/NOTES.md missing `{token}`");
        }
    }
}
