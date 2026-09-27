//! Phase 32.2 (P32-R3 / DQ-32-6, DQ-32-7(a), DQ-32-10): the BAR-window
//! authoring leg and the GSI-11 fixture relocation.
//!
//! (i) The join-time probe leg gains a BAR sibling of 27.6's INTx leg:
//! each type-1 DMAR endpoint scope's six BAR dwords (`0x10..0x24`) are
//! ECAM-read READ-ONLY (no `0xFFFFFFFF` size-probe writes this phase)
//! and decoded by `author_endpoint_bars` — memory BARs author their
//! first ≤4 pages as single-page `MmioWindow`s (`len=0x1000`, inside
//! the 26.5 restrict, zero contract change); I/O BARs journal `BarIo`
//! and are never authored (DQ-32-10: no ring-3 port-I/O door exists).
//! The verdict journal `ENDPOINT_MMIO_VERDICTS` is the sibling of
//! `ENDPOINT_IRQ_VERDICTS`; its emitted markers are `[P32-MMIO] probe`
//! and `[P32-MMIO] author` with verdict variants
//! `BarWindow`/`BarIo`/`BarAbsent`/`BarUnaligned`/`BarReserved`/
//! `BarConflict`/`WindowBound`/`Unprobed`/`RecordAbsent`.
//!
//! (ii) DQ-32-7(a): `DECLARED_TEST_DEVICE_IRQ` relocates 11 → 5 — a
//! line with NO record anywhere in the 27.6 IRQ journal across the
//! committed TCG corpus (probed lines were only 10/11/255; authored
//! 10; collided 11/10; PinAbsent 255 — line 5 is provably free). The
//! `isa-serial` fixture arg, tcg_driver's `EXPECT_IRQ`, init's
//! `uart_irq5_pulse`, and every committed log naming line 11 re-pin
//! to match.
//!
//! REAL behavioral coverage (production sources by `#[path]`):
//! - `apply_dmar_inventory_with_probes` — the exact helper
//!   `install_from_madt` now calls — per-BAR gate semantics:
//!   BarWindow / BarIo / BarAbsent / BarUnaligned / BarReserved /
//!   BarConflict / WindowBound / Unprobed / RecordAbsent, journaled in
//!   endpoint × BAR-slot order.
//! - Window bounds/ordering (record's declared windows are the BAR's
//!   first ≤4 pages in page order), the fail-closed `MmioWindow::new`
//!   rejects, the `MAX_MMIO_WINDOWS` capacity bound, and the global
//!   non-overlap re-check (`author_mmio_window`).
//! - The relocated declared singleton: `DECLARED_TEST_DEVICE_IRQ == 5`
//!   authors cleanly; `00:02.0`/`00:03.0` INTxA probes mint `Authored`
//!   instead of `IsaCollision` vs the fixture.
//! - Delivery: authored windows publish into the InventoryPage's
//!   `mmio[]` (≤ `INVENTORY_MAX_MMIO` = `MAX_MMIO_WINDOWS`) and mint
//!   consecutive IoMem cap slots in the DDENV entry.

#[cfg(test)]
mod tests {
    use crate::acpi::dmar::{
        DeviceScope as DmarDeviceScope, DeviceScopePath, DmarTable, Drhd, DMAR_SCOPE_TYPE_ENDPOINT,
    };
    use crate::ddenv::{device_window_len, Ddenv, DDENV_CLASS_GENERIC};
    use crate::inventory::{InventoryPage, ResolvedClaim, INVENTORY_MAX_MMIO};
    use crate::inventory_fill::fill_inventory_page;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::device_tree::{
        DeviceId, DeviceTree, DeviceType, MmioWindow, PlatformDevice, MAX_BINDABLE_IRQ_LINE,
        MAX_MMIO_WINDOWS,
    };
    use crate::platform::interrupt::{InterruptSource, IrqPolarity, IrqTrigger, PciBdf};
    use crate::platform::iommu_wiring::{
        author_endpoint_bars, EndpointBarProbe, EndpointIrqProbe, EndpointIrqVerdict,
        EndpointMmioVerdict, MAX_BAR_PROBES, MAX_IRQ_PROBES, MAX_MMIO_VERDICTS, PCI_BAR_SLOTS,
    };
    use crate::platform::wiring::{
        apply_dmar_inventory_with_probes, DECLARED_TEST_DEVICE_IRQ,
    };
    use crate::source_pins::read_anchor;
    use crate::syscall_abi::CLAIM_ACCESS_EXCLUSIVE;

    const ECAM: &str = "kernel/src/pci/ecam.rs";
    const MAIN: &str = "kernel/src/main.rs";
    const WIRING: &str = "kernel/src/platform/wiring.rs";
    const IOMMU_WIRING: &str = "kernel/src/platform/iommu_wiring.rs";
    const TCG_DRIVER: &str = "tcg_driver/src/main.rs";
    const INIT_LOADER: &str = "init/src/loader.rs";
    // Re-aim (wave-a-c4): the tcg choreo lives in bootcheck.
    const CHOREO: &str = "bootcheck/src/choreo.rs";
    const TCG_RUNNER: &str = "tools/run-r24-6b-tcg.sh";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    // ── small builders (r27_6 idiom) ───────────────────────────────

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

    fn bar_probe(bdf: PciBdf, bars: [u32; PCI_BAR_SLOTS]) -> EndpointBarProbe {
        EndpointBarProbe {
            bdf,
            bars,
            masks: [0; PCI_BAR_SLOTS],
            rom_bar: 0,
            rom_mask: 0,
        }
    }

    /// Probe carrying real size masks (33.3): `masks[i]` is the
    /// size-probe read-back for BAR dword `i`.
    fn bar_probe_sized(
        bdf: PciBdf,
        bars: [u32; PCI_BAR_SLOTS],
        masks: [u32; PCI_BAR_SLOTS],
    ) -> EndpointBarProbe {
        EndpointBarProbe {
            bdf,
            bars,
            masks,
            rom_bar: 0,
            rom_mask: 0,
        }
    }

    /// The 16 KiB mem32 mask — `~(0x4000-1)` in the address bits.
    const MASK_16K: u32 = 0xFFFF_C000;
    /// The 128 KiB mem32 mask — `~(0x20000-1)` (the real e1000 BAR0).
    const MASK_128K: u32 = 0xFFFE_0000;

    /// Register the relocated declared test-device fixture — the exact
    /// record `author_declared_resources` installs (namespace 1, id 0,
    /// tag 0x10, `LegacyIsaLine{DECLARED_TEST_DEVICE_IRQ}`), plus one
    /// MMIO page at the declared phys.
    fn declared_fixture(tree: &mut DeviceTree<512>) {
        tree.register_device(
            PlatformDevice::new(
                DeviceId::platform(1, 0),
                DeviceType::Generic(0x10),
                DeviceCapabilities::from_bits(DeviceCapabilities::INTERRUPT),
                InterruptSource::LegacyIsaLine {
                    line: DECLARED_TEST_DEVICE_IRQ,
                },
            )
            .try_with_mmio_window(0xFE80_0000, 0x1000)
            .expect("declared mmio")
            .try_with_irq_source(InterruptSource::LegacyIsaLine {
                line: DECLARED_TEST_DEVICE_IRQ,
            })
            .expect("declared source"),
        )
        .expect("declared fixture registers");
    }

    /// The production join path with both probe kinds — the exact
    /// helper `install_from_madt` calls.
    fn join_with_probes(
        scopes: &[DmarDeviceScope],
        probes: &[EndpointIrqProbe],
        bar_probes: &[EndpointBarProbe],
    ) -> (
        DeviceTree<512>,
        heapless::Vec<(PciBdf, EndpointIrqVerdict), MAX_IRQ_PROBES>,
        heapless::Vec<(PciBdf, EndpointMmioVerdict), MAX_MMIO_VERDICTS>,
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
            bar_probes,
            &[],
            &mut verdicts,
            &mut mmio_verdicts,
        )
        .expect("join must succeed");
        (tree, verdicts, mmio_verdicts)
    }

    fn mmio_windows(tree: &DeviceTree<512>, bdf: PciBdf) -> Vec<(u64, u64)> {
        tree.device(&DeviceId::Pci(bdf))
            .expect("record exists")
            .resources()
            .mmio_windows()
            .map(|w| (w.phys(), w.len()))
            .collect()
    }

    // ── DQ-32-7(a): the relocated declared line ────────────────────

    /// The declared singleton moved to GSI 5 — a line with no record
    /// anywhere in the 27.6 IRQ journal across the committed TCG
    /// corpus (probed: 10/11/255 only; authored: 10; collided: 11/10;
    /// PinAbsent: 255; declared: 11). Journal proof is enumerated in
    /// `kernel/logs/solo-integration/r32-2-bar.cmd.txt`.
    #[test]
    fn declared_line_relocated_to_five() {
        assert_eq!(DECLARED_TEST_DEVICE_IRQ, 5);
        assert!(DECLARED_TEST_DEVICE_IRQ < MAX_BINDABLE_IRQ_LINE, "must stay bindable");
        let wiring = flat(&read_anchor(WIRING));
        assert!(
            wiring.contains("DECLARED_TEST_DEVICE_IRQ:u16=5"),
            "wiring.rs must declare the fixture on GSI 5"
        );
    }

    /// The relocated declared line authors cleanly: the fixture
    /// registers with no collision, and an endpoint probed on the
    /// fixture's NEW line still refuses (the collision gate moved
    /// with the constant — shared-IRQ stays the §11 deferral).
    #[test]
    fn relocated_declared_line_authors_and_still_gates() {
        let mut tree = DeviceTree::<512>::new();
        declared_fixture(&mut tree);
        let mut table = dmar_table();
        push_drhd(
            &mut table,
            &[raw_endpoint(0, 4, 0), raw_endpoint(0, 5, 0)],
        );
        let mut verdicts = heapless::Vec::new();
        let mut mmio_verdicts = heapless::Vec::new();
        apply_dmar_inventory_with_probes(
            &mut tree,
            &table,
            &[
                probe(bdf(0, 4, 0), 1, 11), // the freed line: authors now
                probe(bdf(0, 5, 0), 1, DECLARED_TEST_DEVICE_IRQ as u8), // still refuses
            ],
            &[],
            &[],
            &mut verdicts,
            &mut mmio_verdicts,
        )
        .expect("join must succeed");
        assert_eq!(
            verdicts.as_slice(),
            &[
                (
                    bdf(0, 4, 0),
                    EndpointIrqVerdict::Authored {
                        gsi: 11,
                        trigger: IrqTrigger::Level,
                        polarity: IrqPolarity::ActiveLow,
                    }
                ),
                (
                    bdf(0, 5, 0),
                    EndpointIrqVerdict::IsaCollision {
                        line: DECLARED_TEST_DEVICE_IRQ
                    }
                ),
            ],
        );
    }

    /// The TCG journal shape the relocation unlocks: q35's INTxA
    /// endpoints 00:02.0/00:03.0 probed on distinct lines mint
    /// `Authored` verdicts — no `IsaCollision` vs the fixture (before
    /// the move BOTH verdicted `IsaCollision{11}`).
    #[test]
    fn intxa_endpoints_mint_authored_not_isacollision() {
        let mut tree = DeviceTree::<512>::new();
        declared_fixture(&mut tree);
        let mut table = dmar_table();
        push_drhd(
            &mut table,
            &[raw_endpoint(0, 2, 0), raw_endpoint(0, 3, 0)],
        );
        let mut verdicts = heapless::Vec::new();
        let mut mmio_verdicts = heapless::Vec::new();
        apply_dmar_inventory_with_probes(
            &mut tree,
            &table,
            &[
                probe(bdf(0, 2, 0), 1, 11), // e1000-class endpoint
                probe(bdf(0, 3, 0), 1, 16), // vblk-class endpoint
            ],
            &[],
            &[],
            &mut verdicts,
            &mut mmio_verdicts,
        )
        .expect("join must succeed");
        // Journal output pinned on the synthetic fixture: both author —
        // the declared singleton no longer squats on either line. 36.5:
        // no ISOs in the synthetic table → the conforming PCI-INTx
        // default (level/low) is the authored shape.
        assert_eq!(
            verdicts.as_slice(),
            &[
                (
                    bdf(0, 2, 0),
                    EndpointIrqVerdict::Authored {
                        gsi: 11,
                        trigger: IrqTrigger::Level,
                        polarity: IrqPolarity::ActiveLow,
                    }
                ),
                (
                    bdf(0, 3, 0),
                    EndpointIrqVerdict::Authored {
                        gsi: 16,
                        trigger: IrqTrigger::Level,
                        polarity: IrqPolarity::ActiveLow,
                    }
                ),
            ],
        );
        assert!(tree
            .device(&DeviceId::Pci(bdf(0, 2, 0)))
            .expect("record")
            .resources()
            .irq_sources()
            .any(|s| s.source() == InterruptSource::LegacyIsaLine { line: 11 }));
    }

    /// The real TCG routing shape: both INTxA endpoints share GSI 11 —
    /// the first authors (the relocation freed it), the second collides
    /// vs the AUTHORED line (shared-IRQ deferral), never vs the
    /// fixture.
    #[test]
    fn shared_routed_line_first_authors_second_collides() {
        let mut tree = DeviceTree::<512>::new();
        declared_fixture(&mut tree);
        let mut table = dmar_table();
        push_drhd(
            &mut table,
            &[raw_endpoint(0, 2, 0), raw_endpoint(0, 3, 0)],
        );
        let mut verdicts = heapless::Vec::new();
        let mut mmio_verdicts = heapless::Vec::new();
        apply_dmar_inventory_with_probes(
            &mut tree,
            &table,
            &[probe(bdf(0, 2, 0), 1, 11), probe(bdf(0, 3, 0), 1, 11)],
            &[],
            &[],
            &mut verdicts,
            &mut mmio_verdicts,
        )
        .expect("join must succeed");
        assert_eq!(
            verdicts.as_slice(),
            &[
                (
                    bdf(0, 2, 0),
                    EndpointIrqVerdict::Authored {
                        gsi: 11,
                        trigger: IrqTrigger::Level,
                        polarity: IrqPolarity::ActiveLow,
                    }
                ),
                (bdf(0, 3, 0), EndpointIrqVerdict::IsaCollision { line: 11 }),
            ],
        );
    }

    // ── DQ-32-6: BAR decode + per-page window authoring ────────────

    /// A 32-bit memory BAR authors ONE `MmioWindow` covering its whole
    /// probed extent (33.3 / DQ-33-3) — the fabricated ≤4-page prefix
    /// is gone; the record describes the real device.
    #[test]
    fn memory_bar_authors_whole_extent() {
        let e = bdf(0, 2, 0);
        let (tree, _, mmio) = join_with_probes(
            &[raw_endpoint(0, 2, 0)],
            &[],
            &[bar_probe_sized(
                e,
                [0xFE40_0000, 0, 0, 0, 0, 0],
                [MASK_16K, 0, 0, 0, 0, 0],
            )],
        );
        assert_eq!(
            mmio.as_slice(),
            &[
                (
                    e,
                    EndpointMmioVerdict::BarWindow {
                        bar: 0,
                        phys: 0xFE40_0000,
                        pages: 4
                    }
                ),
                (e, EndpointMmioVerdict::BarAbsent { bar: 1 }),
                (e, EndpointMmioVerdict::BarAbsent { bar: 2 }),
                (e, EndpointMmioVerdict::BarAbsent { bar: 3 }),
                (e, EndpointMmioVerdict::BarAbsent { bar: 4 }),
                (e, EndpointMmioVerdict::BarAbsent { bar: 5 }),
                (e, EndpointMmioVerdict::BarAbsent { bar: 6 }),
            ],
        );
        assert_eq!(
            mmio_windows(&tree, e),
            vec![(0xFE40_0000, 0x4000)],
            "ONE window at the BAR's real 16 KiB extent"
        );
    }

    /// The real e1000 shape: BAR0's probed 128 KiB extent authors one
    /// 32-page window — the §33.3 evidence the TCG leg consumes.
    #[test]
    fn e1000_bar0_authors_128kib_extent() {
        let e = bdf(0, 2, 0);
        let (tree, _, mmio) = join_with_probes(
            &[raw_endpoint(0, 2, 0)],
            &[],
            &[bar_probe_sized(
                e,
                [0xC10A_0000, 0xC108_0000, 0x6061, 0xC10C_0000, 0, 0],
                [MASK_128K, MASK_128K, 0xFFFF_FFC0, 0xFFFF_C000, 0, 0],
            )],
        );
        assert_eq!(
            mmio.as_slice()[0],
            (
                e,
                EndpointMmioVerdict::BarWindow {
                    bar: 0,
                    phys: 0xC10A_0000,
                    pages: 32
                }
            ),
            "BAR0 authors its real 128 KiB / 32-page extent"
        );
        assert_eq!(
            mmio.as_slice()[1],
            (
                e,
                EndpointMmioVerdict::BarWindow {
                    bar: 1,
                    phys: 0xC108_0000,
                    pages: 32
                }
            ),
            "BAR1 authors too — the record stays honest (curation is guest-facing only)"
        );
        assert_eq!(
            mmio.as_slice()[2],
            (e, EndpointMmioVerdict::BarIo { bar: 2, port: 0x6060 }),
            "BAR2's I/O port is recorded, never authored"
        );
        assert_eq!(
            mmio.as_slice()[3],
            (
                e,
                EndpointMmioVerdict::BarWindow {
                    bar: 3,
                    phys: 0xC10C_0000,
                    pages: 4
                }
            ),
            "BAR3 (MSI-X window BAR) authors its 16 KiB extent"
        );
        assert_eq!(
            mmio_windows(&tree, e),
            vec![
                (0xC10A_0000, 0x2_0000),
                (0xC108_0000, 0x2_0000),
                (0xC10C_0000, 0x4000)
            ],
            "three authored windows — 68 pages, 3 of 4 record slots"
        );
    }

    /// A memory BAR whose size-probe mask never landed (all-zero
    /// read-back — write refused, or the BAR isn't really
    /// programmable) verdicts `BarUnsized` and authors NOTHING —
    /// 33.3's replacement for the fabricated ≤4-page prefix.
    #[test]
    fn unsized_memory_bar_journals_barunsized() {
        let e = bdf(0, 2, 0);
        let (tree, _, mmio) = join_with_probes(
            &[raw_endpoint(0, 2, 0)],
            &[],
            &[bar_probe(e, [0xFE40_0000, 0, 0, 0, 0, 0])],
        );
        assert_eq!(
            mmio.as_slice()[0],
            (e, EndpointMmioVerdict::BarUnsized { bar: 0 }),
            "no mask → no fabricated extent"
        );
        assert!(mmio_windows(&tree, e).is_empty());
    }

    /// An I/O BAR (bit 0 set) journals `BarIo` with its port base and
    /// authors nothing — DQ-32-10: no ring-3 port-I/O door exists.
    #[test]
    fn io_bar_recorded_not_authored() {
        let e = bdf(0, 2, 0);
        let (tree, _, mmio) = join_with_probes(
            &[raw_endpoint(0, 2, 0)],
            &[],
            &[bar_probe_sized(
                e,
                [0x0000_C001, 0, 0, 0, 0, 0],
                [0xFFFF_FFC0, 0, 0, 0, 0, 0],
            )],
        );
        assert_eq!(
            mmio.as_slice(),
            &[
                (e, EndpointMmioVerdict::BarIo { bar: 0, port: 0xC000 }),
                (e, EndpointMmioVerdict::BarAbsent { bar: 1 }),
                (e, EndpointMmioVerdict::BarAbsent { bar: 2 }),
                (e, EndpointMmioVerdict::BarAbsent { bar: 3 }),
                (e, EndpointMmioVerdict::BarAbsent { bar: 4 }),
                (e, EndpointMmioVerdict::BarAbsent { bar: 5 }),
                (e, EndpointMmioVerdict::BarAbsent { bar: 6 }),
            ],
        );
        assert!(mmio_windows(&tree, e).is_empty());
    }

    /// An all-zero BAR set journals `BarAbsent` per slot; nothing
    /// authored.
    #[test]
    fn zero_bars_journal_absent() {
        let e = bdf(0, 2, 0);
        let (tree, _, mmio) = join_with_probes(
            &[raw_endpoint(0, 2, 0)],
            &[],
            &[bar_probe(e, [0; 6])],
        );
        assert_eq!(
            mmio.as_slice(),
            &[
                (e, EndpointMmioVerdict::BarAbsent { bar: 0 }),
                (e, EndpointMmioVerdict::BarAbsent { bar: 1 }),
                (e, EndpointMmioVerdict::BarAbsent { bar: 2 }),
                (e, EndpointMmioVerdict::BarAbsent { bar: 3 }),
                (e, EndpointMmioVerdict::BarAbsent { bar: 4 }),
                (e, EndpointMmioVerdict::BarAbsent { bar: 5 }),
                (e, EndpointMmioVerdict::BarAbsent { bar: 6 }),
            ],
        );
        assert!(mmio_windows(&tree, e).is_empty());
    }

    /// A memory BAR whose base is not 4 KiB-aligned can never anchor a
    /// `MmioWindow` — `BarUnaligned`, nothing authored (fail-closed).
    #[test]
    fn unaligned_memory_bar_refuses() {
        let e = bdf(0, 2, 0);
        let (tree, _, mmio) = join_with_probes(
            &[raw_endpoint(0, 2, 0)],
            &[],
            &[bar_probe_sized(
                e,
                [0xFE40_0800, 0, 0, 0, 0, 0],
                [MASK_16K, 0, 0, 0, 0, 0],
            )],
        );
        assert_eq!(
            mmio.as_slice()[0],
            (
                e,
                EndpointMmioVerdict::BarUnaligned {
                    bar: 0,
                    phys: 0xFE40_0800
                }
            ),
        );
        assert!(mmio_windows(&tree, e).is_empty());
    }

    /// Reserved memory-type encodings (0b01 / 0b11 in bits 2:1) refuse
    /// as `BarReserved` — malformed BAR, nothing authored.
    #[test]
    fn reserved_bar_type_refuses() {
        let e = bdf(0, 2, 0);
        let (tree, _, mmio) = join_with_probes(
            &[raw_endpoint(0, 2, 0)],
            &[],
            &[bar_probe(e, [0xFE40_0002, 0xFE40_0006, 0, 0, 0, 0])],
        );
        assert_eq!(
            mmio.as_slice()[0],
            (e, EndpointMmioVerdict::BarReserved { bar: 0 }),
        );
        assert_eq!(
            mmio.as_slice()[1],
            (e, EndpointMmioVerdict::BarReserved { bar: 1 }),
        );
        assert!(mmio_windows(&tree, e).is_empty());
    }

    /// A 64-bit memory BAR merges its high dword from the next slot —
    /// which is then NOT evaluated as a BAR of its own. The size mask
    /// spans both dwords: `masks[1]` carries the upper extent bits.
    #[test]
    fn mem64_bar_consumes_high_slot() {
        let e = bdf(0, 2, 0);
        let (tree, _, mmio) = join_with_probes(
            &[raw_endpoint(0, 2, 0)],
            &[],
            &[bar_probe_sized(
                e,
                [0x0000_0004, 0x0000_0001, 0, 0, 0, 0],
                // 16 KiB extent: low mask ~(0x4000-1)|type, high all-ones.
                [0xFFFF_C004, 0xFFFF_FFFF, 0, 0, 0, 0],
            )],
        );
        assert_eq!(
            mmio.as_slice(),
            &[
                (
                    e,
                    EndpointMmioVerdict::BarWindow {
                        bar: 0,
                        phys: 0x1_0000_0000,
                        pages: 4
                    }
                ),
                (e, EndpointMmioVerdict::BarAbsent { bar: 2 }),
                (e, EndpointMmioVerdict::BarAbsent { bar: 3 }),
                (e, EndpointMmioVerdict::BarAbsent { bar: 4 }),
                (e, EndpointMmioVerdict::BarAbsent { bar: 5 }),
                (e, EndpointMmioVerdict::BarAbsent { bar: 6 }),
            ],
            "slot 1 carries the 64-bit high dword — never judged a BAR"
        );
        assert_eq!(
            mmio_windows(&tree, e)[0],
            (0x1_0000_0000, 0x4000)
        );
    }

    /// `MAX_MMIO_WINDOWS` capacity bound: a FIFTH memory BAR's window
    /// would exceed the record's four-slot list — `WindowBound` and
    /// nothing authored for it (33.3: each BAR consumes one slot at
    /// its whole extent, so the bound is hit by BAR count, not pages).
    #[test]
    fn fifth_memory_bar_hits_window_bound() {
        let e = bdf(0, 2, 0);
        let (tree, _, mmio) = join_with_probes(
            &[raw_endpoint(0, 2, 0)],
            &[],
            &[bar_probe_sized(
                e,
                [
                    0xFE40_0000, 0xFE50_0000, 0xFE60_0000, 0xFE70_0000, 0xFE80_0000, 0,
                ],
                [
                    MASK_16K, MASK_16K, MASK_16K, MASK_16K, MASK_16K, 0,
                ],
            )],
        );
        assert_eq!(
            mmio.as_slice(),
            &[
                (
                    e,
                    EndpointMmioVerdict::BarWindow {
                        bar: 0,
                        phys: 0xFE40_0000,
                        pages: 4
                    }
                ),
                (
                    e,
                    EndpointMmioVerdict::BarWindow {
                        bar: 1,
                        phys: 0xFE50_0000,
                        pages: 4
                    }
                ),
                (
                    e,
                    EndpointMmioVerdict::BarWindow {
                        bar: 2,
                        phys: 0xFE60_0000,
                        pages: 4
                    }
                ),
                (
                    e,
                    EndpointMmioVerdict::BarWindow {
                        bar: 3,
                        phys: 0xFE70_0000,
                        pages: 4
                    }
                ),
                (e, EndpointMmioVerdict::WindowBound { bar: 4 }),
                (e, EndpointMmioVerdict::BarAbsent { bar: 5 }),
                (e, EndpointMmioVerdict::BarAbsent { bar: 6 }),
            ],
        );
        assert_eq!(
            mmio_windows(&tree, e).len(),
            MAX_MMIO_WINDOWS,
            "the record's declared windows cap at MAX_MMIO_WINDOWS"
        );
    }

    /// A window overlapping an already-declared window (another
    /// record's declared MMIO) refuses the BAR's whole extent
    /// atomically (33.3) — `BarConflict` names the refused window's
    /// base; no partial prefix is declared. Global non-overlap
    /// (PM-INV-022) holds post-registration.
    #[test]
    fn overlapping_window_conflicts_atomically() {
        let mut tree = DeviceTree::<512>::new();
        // A pre-existing record owns the BAR's page 2 (0xFE40_2000).
        tree.register_device(
            PlatformDevice::new(
                DeviceId::platform(1, 9),
                DeviceType::Generic(0x11),
                DeviceCapabilities::from_bits(DeviceCapabilities::INTERRUPT),
                InterruptSource::LegacyIsaLine { line: 20 },
            )
            .try_with_mmio_window(0xFE40_2000, 0x1000)
            .expect("pre-declared window"),
        )
        .expect("fixture registers");
        let e = bdf(0, 2, 0);
        let mut table = dmar_table();
        push_drhd(&mut table, &[raw_endpoint(0, 2, 0)]);
        let mut verdicts = heapless::Vec::new();
        let mut mmio_verdicts = heapless::Vec::new();
        apply_dmar_inventory_with_probes(
            &mut tree,
            &table,
            &[],
            &[bar_probe_sized(
                e,
                [0xFE40_0000, 0, 0, 0, 0, 0],
                [MASK_16K, 0, 0, 0, 0, 0],
            )],
            &[],
            &mut verdicts,
            &mut mmio_verdicts,
        )
        .expect("join must succeed");
        assert_eq!(
            mmio_verdicts.as_slice(),
            &[
                (
                    e,
                    EndpointMmioVerdict::BarConflict {
                        bar: 0,
                        phys: 0xFE40_0000
                    }
                ),
                (e, EndpointMmioVerdict::BarAbsent { bar: 1 }),
                (e, EndpointMmioVerdict::BarAbsent { bar: 2 }),
                (e, EndpointMmioVerdict::BarAbsent { bar: 3 }),
                (e, EndpointMmioVerdict::BarAbsent { bar: 4 }),
                (e, EndpointMmioVerdict::BarAbsent { bar: 5 }),
                (e, EndpointMmioVerdict::BarAbsent { bar: 6 }),
            ],
        );
        assert!(
            mmio_windows(&tree, e).is_empty(),
            "the colliding BAR authors nothing — atomic per BAR"
        );
    }

    /// No probe reached the endpoint (no covering MCFG entry or an
    /// ECAM read error at the collector) → `Unprobed`, nothing
    /// authored — fail-closed, never fabricated.
    #[test]
    fn unprobed_endpoint_authors_no_windows() {
        let e = bdf(0, 3, 0);
        let (tree, _, mmio) = join_with_probes(&[raw_endpoint(0, 3, 0)], &[], &[]);
        assert_eq!(
            mmio.as_slice(),
            &[(e, EndpointMmioVerdict::Unprobed)],
        );
        assert!(mmio_windows(&tree, e).is_empty());
    }

    /// A probe whose BDF has no record (defensive — the join authored
    /// every type-1 record; unreachable in the real install path)
    /// verdicts `RecordAbsent`.
    #[test]
    fn probed_bdf_without_record_journals_absent() {
        let e = bdf(0, 2, 0);
        let mut tree = DeviceTree::<512>::new();
        let mut mmio = heapless::Vec::new();
        author_endpoint_bars(
            &mut tree,
            &[e],
            &[bar_probe_sized(
                e,
                [0xFE40_0000, 0, 0, 0, 0, 0],
                [MASK_16K, 0, 0, 0, 0, 0],
            )],
            &mut mmio,
        );
        assert_eq!(
            mmio.as_slice(),
            &[(e, EndpointMmioVerdict::RecordAbsent)],
        );
    }

    /// Fail-closed `MmioWindow::new` rejects — the shape contract the
    /// BAR leg relies on: non-page-shaped or overflowing windows can
    /// never be declared (and therefore never claimed).
    #[test]
    fn mmio_window_new_fail_closed_rejects() {
        assert!(MmioWindow::new(0xFE40_0000, 0).is_err(), "zero len");
        assert!(MmioWindow::new(0xFE40_0800, 0x1000).is_err(), "unaligned phys");
        assert!(MmioWindow::new(0xFE40_0000, 0x0800).is_err(), "unaligned len");
        assert!(MmioWindow::new(u64::MAX - 0x800, 0x1000).is_err(), "overflow");
        assert!(MmioWindow::new(0xFE40_0000, 0x1000).is_ok());
    }

    /// The verdict journal is bounded: every endpoint emits at most
    /// `1 + 2*PCI_BAR_SLOTS` entries (33.3: atomic — one entry per BAR,
    /// the bound is loose but still correct) — `MAX_MMIO_VERDICTS`
    /// covers probes × slots with no truncation.
    #[test]
    fn verdict_journal_bound_covers_worst_case() {
        assert!(MAX_MMIO_VERDICTS >= MAX_BAR_PROBES * (1 + 2 * PCI_BAR_SLOTS));
        // Six memory BARs on one endpoint: BAR0..3 author their whole
        // extents, BAR4 hits WindowBound, BAR5 too — 6 entries total,
        // within bound.
        let e = bdf(0, 2, 0);
        let (tree, _, mmio) = join_with_probes(
            &[raw_endpoint(0, 2, 0)],
            &[],
            &[bar_probe_sized(
                e,
                [
                    0xFE40_0000, 0xFE50_0000, 0xFE60_0000, 0xFE70_0000, 0xFE80_0000, 0xFE90_0000,
                ],
                [MASK_16K; 6],
            )],
        );
        // Six mem BARs: four author (the record's bound), BAR4 and
        // BAR5 hit WindowBound — exactly one verdict per BAR, plus the
        // 38.1 ROM row (absent here — this probe carries rom_bar = 0).
        assert_eq!(mmio.len(), 7);
        assert_eq!(mmio_windows(&tree, e).len(), 4);
    }

    /// Delivery: authored windows publish into the InventoryPage
    /// `mmio[]` in record order (≤ `INVENTORY_MAX_MMIO`), the claim
    /// window covers the window's per-page IoMem run + irq + DMA +
    /// handle slots, and `Ddenv::corroborate` steps slots by pages.
    #[test]
    fn authored_windows_deliver_iomem_slots_into_ddenv() {
        let e = bdf(0, 2, 0); // claim-encoding 0x1000 (bus<<16|dev<<11|fn<<8)
        let (tree, _, _) = join_with_probes(
            &[raw_endpoint(0, 2, 0)],
            &[probe(e, 1, 11)],
            &[bar_probe_sized(
                e,
                [0xFE40_0000, 0, 0, 0, 0, 0],
                [MASK_16K, 0, 0, 0, 0, 0],
            )],
        );
        let mut page = InventoryPage::new();
        fill_inventory_page(&mut page, &tree);
        let rec = page.devices[..page.device_count as usize]
            .iter()
            .find(|d| d.device_id == 0x1000)
            .expect("the endpoint record publishes");
        assert_eq!(rec.mmio_count, 1, "33.3: one window, whole extent");
        assert_eq!(rec.overflow, 0);
        assert_eq!(rec.mmio[0].phys, 0xFE40_0000);
        assert_eq!(rec.mmio[0].len, 0x4000);
        assert_eq!(rec.irq_count, 1);
        assert_eq!(rec.irq_lines[0], 11);
        assert_eq!(rec.has_dma_scope, 1);

        let resolved = page
            .resolve(0, 0x1000, DDENV_CLASS_GENERIC, 0x30)
            .expect("resolve");
        let ResolvedClaim::Device { window_len, .. } = resolved else {
            panic!("device claim expected");
        };
        // §2.2 (33.3): mmio(4 pages) + irq(1) + dma(1) + handle(1) = 7.
        assert_eq!(
            window_len,
            device_window_len(&rec.mmio[..rec.mmio_count as usize], 1, true)
        );
        assert_eq!(window_len, 7);

        let mut env = Ddenv::new();
        env.corroborate(
            0,
            &page,
            resolved,
            0,
            0x1000,
            DDENV_CLASS_GENERIC,
            CLAIM_ACCESS_EXCLUSIVE as u8,
            64,
            1,
        );
        let entry = &env.devices[0];
        assert_eq!(entry.mmio_count, 1);
        // The single DDENV entry names the FIRST page's cap slot; the
        // claim's page run occupies slots 64..68.
        assert_eq!(entry.mmio[0].phys_base, 0xFE40_0000);
        assert_eq!(entry.mmio[0].len, 0x4000);
        assert_eq!(u64::from(entry.mmio[0].cap_slot), 64);
        assert_eq!(entry.irq[0].cap_slot, 68);
        assert_eq!(entry.dma_authority_slot, 69);
        assert_eq!(entry.handle_slot, 70);
    }

    /// `INVENTORY_MAX_MMIO` parity: the publish bound exactly covers
    /// the record bound — an authored record can never overflow the
    /// inventory entry (INV_DEV_MMIO_TRUNCATED stays unreachable).
    #[test]
    fn inventory_bound_covers_window_bound() {
        assert_eq!(INVENTORY_MAX_MMIO, MAX_MMIO_WINDOWS);
    }

    // ── Source pins: probe leg, journal plumbing, marker strings ───

    /// The READ leg stays read-only: `read_bar_dwords` exists with
    /// six `0x10..0x24` dword reads and no write path (DQ-32-6). 33.3
    /// moves the size-probe arming into main.rs's collect leg
    /// (`write_config_u32` all-ones → `read_bar_dwords` → restore).
    #[test]
    fn main_rs_probe_arms_then_restores_pin() {
        let main = flat(&read_anchor(MAIN));
        assert!(
            main.contains("pci::ecam::write_config_u32(entry,pci_bdf,offset,0xFFFF_FFFF,)"),
            "main.rs missing the all-ones size-probe arm"
        );
        assert!(
            main.contains("masks=0x{:08x}"),
            "the probe marker carries the size masks"
        );
    }
    #[test]
    fn ecam_bar_probe_is_read_only_pin() {
        let src = flat(&read_anchor(ECAM));
        for token in [
            "pubfnread_bar_dwords(entry:&McfgEntry,bdf:Bdf)->Result<[u32;6],PciError>",
            "read_config_u32(entry,bdf,BAR0_OFFSET+indexasu16*4)",
        ] {
            assert!(src.contains(token), "ecam.rs missing {token}");
        }
        let fnsrc = &src[src.find("pubfnread_bar_dwords").expect("read_bar_dwords")..];
        // `read_config_dump` is the next function — bound the body.
        let fnsrc = &fnsrc[..fnsrc.find("pubfnread_config_dump").expect("fn end")];
        // The function body contains no write — read-only per DQ-32-6.
        assert!(
            !fnsrc.contains("write_config_u32"),
            "the BAR probe must not write config space"
        );
    }

    /// Journal plumbing: `install_from_madt` locks both journals and
    /// calls the `_with_probes` variant; `main.rs` collects both probe
    /// kinds and emits both marker lines.
    #[test]
    fn mmio_journal_wiring_pin() {
        let wiring = flat(&read_anchor(WIRING));
        for token in [
            "pubendpoint_bars:",
            "pubstaticENDPOINT_MMIO_VERDICTS:",
            "apply_dmar_inventory_with_probes(&mutstate.device_tree,dmar,&hints.endpoint_irq,&hints.endpoint_bars,isos.as_slice(),&mutverdicts,&mutmmio_verdicts,)",
            "author_endpoint_bars(tree,endpoint_bdfs.as_slice(),bar_probes,mmio_verdicts)",
        ] {
            assert!(wiring.contains(token), "wiring.rs missing {token}");
        }
        let main = flat(&read_anchor(MAIN));
        for token in [
            "collect_endpoint_bar_probes(dmar.as_ref(),mcfg)",
            "endpoint_bars,",
            "[P32-MMIO]probe{}bars=",
            "[P32-MMIO]authorbdfseg=",
            "pci::ecam::read_bar_dwords(entry,pci_bdf)",
        ] {
            assert!(main.contains(token), "main.rs missing {token}");
        }
    }

    /// The verdict-variant marker strings `32.4` pins: the enum names
    /// emit verbatim through `{:?}` — pinned by source token AND by
    /// formatting one verdict of each authored kind.
    #[test]
    fn verdict_marker_strings_pin() {
        let src = flat(&read_anchor(IOMMU_WIRING));
        for token in [
            "pubenumEndpointMmioVerdict",
            "BarWindow{",
            "bar:u8,",
            "phys:u64,",
            "pages:u32,",
            "BarIo{",
            "port:u32,",
            "BarAbsent{",
            "BarUnsized{",
            "BarUnaligned{",
            "BarReserved{",
            "BarConflict{",
            "WindowBound{",
            "Unprobed,",
            "RecordAbsent,",
        ] {
            assert!(src.contains(token), "iommu_wiring.rs missing {token}");
        }
        // The emitted Debug shape a TCG pin will name verbatim.
        assert_eq!(
            format!(
                "{:?}",
                EndpointMmioVerdict::BarWindow {
                    bar: 0,
                    phys: 0xFE40_0000,
                    pages: 4
                }
            ),
            "BarWindow { bar: 0, phys: 4265607168, pages: 4 }"
        );
    }

    /// Relocation collateral: the fixture arg, driver expectation, and
    /// init pulse all name the new line — a committed file can no
    /// longer wire `irq=11` to the fixture.
    #[test]
    fn fixture_relocation_pins() {
        let driver = flat(&read_anchor(TCG_DRIVER));
        for token in ["EXPECT_IRQ:u64=5", "dev.irq[0].line==EXPECT_IRQasu16"] {
            assert!(driver.contains(token), "tcg_driver missing {token}");
        }
        // Re-aim (wave-a-c4): the pulse helper moved to the
        // bootcheck domain's choreo.rs with the tcg thread.
        let choreo = flat(&read_anchor(CHOREO));
        for token in ["fnuart_irq5_pulse()", "uart_irq5_pulse();"] {
            assert!(choreo.contains(token), "choreo.rs missing {token}");
        }
        assert!(
            !choreo.contains("uart_irq11_pulse"),
            "the old pulse name must be gone"
        );
        let runner = flat(&read_anchor(TCG_RUNNER));
        assert!(
            runner.contains("isa-serial,iobase=0x3e8,irq=5"),
            "the runner must wire the fixture to GSI 5"
        );
        assert!(
            !runner.contains("irq=11"),
            "the runner must not wire the fixture to GSI 11"
        );
    }
}
