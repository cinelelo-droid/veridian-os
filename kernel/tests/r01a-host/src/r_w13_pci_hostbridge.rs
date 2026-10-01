//! Pins for lane `w13-pci-hostbridge` -- the honest PCI config
//! mechanism-1 surface the linux_leg carrier's guest probes: until
//! this lane the leg carried a flat `u32` latch at 0xCF8 and a
//! two-slot virtio decode on 0xCFC..=0xCFF; no function sat at
//! 00:00.0, so the guest's `pci_sanity_check` (the class/vendor scan
//! behind `pci_direct_probe`) found no host bridge, no Intel/Compaq
//! vendor, and no VGA -- `raw_pci_ops` stayed NULL and every virtio
//! function was guest-invisible (rev-w13-virtio-rng F-1).
//!
//!   * `vmm_smoke/src/boot/pcihost.rs` -- `PciCf8` (the
//!     byte-windowed CONFIG_ADDRESS latch: enable(31)/bus(23:16)/
//!     dev(15:11)/func(10:8)/reg masked 0xFC; sub-dword writes merge
//!     lanes; reads window with a 0xFF dead fill), `PciCf8::route`
//!     (enable-gated bus-0 dispatch to the mounted topology --
//!     Function(off)/Absent/Disabled), `PciHostBridge` (the
//!     corr-w13-virtio-rng lane's i440FX 82441FX PMC identity
//!     0x8086:0x1237 rev 02, class 0x0600 -- one function satisfying
//!     BOTH pci_sanity_check predicates -- now carrying malformed
//!     and RO-drop ledgers), and `PciCensus` (the leg's per-cycle
//!     evidence counters).
//!   * `vmm_smoke/src/linux_leg.rs` -- the fused I/O-exit dispatch
//!     partitions each access's byte lanes between the CF8 latch
//!     window (0xCF8..0xCFC) and the CFC data window (0xCFC..0xD00);
//!     lanes past 0xCFF drop/0xFF dead. `w11_cfg_decode` re-homed
//!     over `&PciCf8` returns the slot table the w11/w12 cfg helpers
//!     index (0 blk, 1 net, 2 rng, 3=`pcihost::HOST_SLOT` host
//!     bridge).
//!
//! The corr-w13-virtio-rng lane's 00:00.0 arm merged mid-lane; this
//! lane built on it per the work order's fuse clause -- the model
//! stays theirs, the mechanism types are this lane's; the rng rides
//! slot 2 at 00:04.0.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use crate::vmm_boot::pcihost::{self, PciCf8, PciFunc, PciHostBridge, PciRoute};

    const PCIHOST_RS: &str = "vmm_smoke/src/boot/pcihost.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const MOD_RS: &str = "vmm_smoke/src/boot/mod.rs";
    const ADR: &str = "docs/adr/W13_PCI_HOSTBRIDGE.md";
    const LANE_DOC: &str = "docs/tracku/W13_PCI_HOSTBRIDGE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w13-pci-hostbridge.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// A type-1 CONFIG_ADDRESS dword: enable + bus/dev/func/reg.
    fn addr(bus: u8, dev: u8, func: u8, reg: u8) -> u32 {
        0x8000_0000
            | (u32::from(bus) << 16)
            | (u32::from(dev) << 11)
            | (u32::from(func) << 8)
            | u32::from(reg)
    }

    /// CF8 latch fields: reset is all-zero/disabled; a dword write
    /// latches enable + bus + dev + func + the dword-aligned reg
    /// field (bits 1:0 masked); a dword read returns the latch.
    #[test]
    fn cf8_latch_fields() {
        let mut cf8 = PciCf8::new();
        assert_eq!(cf8.raw(), 0, "reset latch is zero");
        assert!(!cf8.enabled(), "reset disables every decode");
        cf8.write(0, 4, addr(0, 2, 0, 0x43));
        assert!(cf8.enabled());
        assert_eq!(cf8.bus(), 0);
        assert_eq!(cf8.dev(), 2);
        assert_eq!(cf8.func(), 0);
        assert_eq!(cf8.reg(), 0x40, "reg field masks to 0xFC");
        assert_eq!(cf8.read(0, 4), addr(0, 2, 0, 0x43));
    }

    /// Sub-dword latch semantics: byte-lane merges (the guest's
    /// `pci_check_type1` strobe `outb(0x01, 0xCFB)` lands on lane 3
    /// only) and windowed reads with the dead 0xFF fill past lane 3.
    #[test]
    fn cf8_sub_dword_lanes_and_windowed_reads() {
        let mut cf8 = PciCf8::new();
        cf8.write(0, 4, 0x8000_1040);
        // outb(0x01, 0xCFB): one lane written, three preserved.
        cf8.write(3, 1, 0x01);
        assert_eq!(cf8.raw(), 0x0100_1040, "lane-3 byte merge");
        assert!(!cf8.enabled(), "the strobe cleared bit 31");
        // Restore the dword; a 2-byte write merges lanes 0-1.
        cf8.write(0, 2, 0x00FC);
        assert_eq!(cf8.raw(), 0x0100_00FC, "word merge at lane 0");
        // inl(0xCF8) read-back is the probe's second probe shape.
        cf8.write(0, 4, 0x8000_0000);
        assert_eq!(cf8.read(0, 4), 0x8000_0000);
        assert!(cf8.enabled());
        // A byte read at lane 3 returns just the enable byte.
        assert_eq!(cf8.read(3, 1), 0x80);
        // Lanes past the window read the dead-bus fill.
        assert_eq!(cf8.read(3, 4), 0xFFFF_FF80);
        assert_eq!(cf8.read(2, 4), 0xFFFF_8000);
    }

    /// The route matrix: enable gates everything; bus 0 func 0
    /// dispatches to the mounted topology by dev; every other slot is
    /// Absent; a clear latch is Disabled.
    #[test]
    fn route_dispatch_matrix() {
        let mut cf8 = PciCf8::new();
        cf8.write(0, 4, addr(0, 0, 0, 0x00));
        assert!(matches!(
            cf8.route(0),
            PciRoute::Function(PciFunc::HostBridge, 0)
        ));
        cf8.write(0, 4, addr(0, 2, 0, 0x10));
        assert!(matches!(
            cf8.route(0),
            PciRoute::Function(PciFunc::VirtioBlk, 0x10)
        ));
        cf8.write(0, 4, addr(0, 3, 0, 0x04));
        assert!(matches!(
            cf8.route(0),
            PciRoute::Function(PciFunc::VirtioNet, 0x04)
        ));
        cf8.write(0, 4, addr(0, 4, 0, 0x00));
        assert!(matches!(
            cf8.route(0),
            PciRoute::Function(PciFunc::VirtioRng, 0)
        ));
        // Absent slots: devs with no function, func != 0, bus != 0.
        for (bus, dev, func) in [(0, 1, 0), (0, 31, 0), (0, 2, 1), (1, 2, 0)] {
            cf8.write(0, 4, addr(bus, dev, func, 0));
            assert!(
                matches!(cf8.route(0), PciRoute::Absent),
                "bus {bus} dev {dev} func {func} must route Absent"
            );
        }
        // Disabled latch: any address routes Disabled.
        cf8.write(0, 4, 0);
        assert!(matches!(cf8.route(0), PciRoute::Disabled));
    }

    /// CFC-window offsets compose with the latched reg field: the
    /// access's first byte is `reg + (port - 0xCFC)` -- a read at
    /// 0xCFF under reg 0x08 lands on the class byte at 0x0B.
    #[test]
    fn route_cfc_window_offset_forms() {
        let mut cf8 = PciCf8::new();
        cf8.write(0, 4, addr(0, 0, 0, 0x08));
        assert!(matches!(
            cf8.route(3),
            PciRoute::Function(PciFunc::HostBridge, 0x0B)
        ));
        cf8.write(0, 4, addr(0, 2, 0, 0x00));
        assert!(matches!(
            cf8.route(2),
            PciRoute::Function(PciFunc::VirtioBlk, 0x02)
        ));
    }

    /// The host bridge's reset identity answers BOTH
    /// pci_sanity_check predicates: class word 0x0600 (host bridge)
    /// and the Intel vendor 0x8086, with the i440FX device id,
    /// revision 02, the QEMU subsystem pair, and the INTx-unwired
    /// line/pin bytes (the corr lane's image, verbatim).
    #[test]
    fn host_bridge_identity_satisfies_sanity() {
        let hb = PciHostBridge::new();
        assert_eq!(hb.cfg_read(0x00, 4).unwrap(), 0x1237_8086);
        assert_eq!(hb.cfg_read(0x00, 2).unwrap(), 0x8086, "Intel vendor");
        assert_eq!(hb.cfg_read(0x0A, 2).unwrap(), 0x0600, "host-bridge class");
        assert_eq!(hb.cfg_read(0x08, 1).unwrap(), 0x02, "revision");
        assert_eq!(hb.cfg_read(0x0E, 1).unwrap(), 0x00, "single-fn header");
        assert_eq!(hb.cfg_read(0x2C, 4).unwrap(), 0x1100_1AF4, "QEMU subsys");
        assert_eq!(hb.cfg_read(0x3C, 1).unwrap(), 0xFF, "IRQ line unconnected");
        assert_eq!(hb.cfg_read(0x3D, 1).unwrap(), 0x00, "IRQ pin none");
    }

    /// RO vs RW lanes (the corr model's writable surface): COMMAND
    /// (0x04-0x05), the cache-line/latency pair (0x0C-0x0D), and the
    /// PMC block (0x40..) latch verbatim; every other cell is RO and
    /// the write drops per PCI convention -- a call that dropped at
    /// least one RO lane counts once toward `ro_writes`.
    #[test]
    fn host_bridge_ro_vs_rw_matrix() {
        let mut hb = PciHostBridge::new();
        // The writable cells latch verbatim.
        hb.cfg_write(0x04, 2, 0xFFFF);
        assert_eq!(hb.cfg_read(0x04, 2).unwrap(), 0xFFFF);
        hb.cfg_write(0x0C, 1, 0x08);
        assert_eq!(hb.cfg_read(0x0C, 1).unwrap(), 0x08);
        hb.cfg_write(0x40, 4, 0xDEAD_BEEF);
        assert_eq!(hb.cfg_read(0x40, 4).unwrap(), 0xDEAD_BEEF);
        assert_eq!(hb.ro_writes(), 0, "writable lanes never count");
        // The ID fields are read-only end to end.
        hb.cfg_write(0x00, 4, 0xFFFF_FFFF);
        assert_eq!(hb.cfg_read(0x00, 4).unwrap(), 0x1237_8086);
        assert_eq!(hb.ro_writes(), 1);
        // BAR0 is read-only zero on this function.
        hb.cfg_write(0x10, 4, 0xDEAD_BEEF);
        assert_eq!(hb.cfg_read(0x10, 4).unwrap(), 0);
        assert_eq!(hb.ro_writes(), 2);
        // The INTx pair is RO on this model (INTx unwired).
        hb.cfg_write(0x3C, 1, 0x0B);
        assert_eq!(hb.cfg_read(0x3C, 1).unwrap(), 0xFF, "IRQ line RO");
        assert_eq!(hb.ro_writes(), 3);
        // A mixed write drops only the RO lanes -- partial writes
        // land verbatim on the writable cells and count once.
        hb.cfg_write(0x04, 4, 0xFFFF_FFFF);
        assert_eq!(hb.cfg_read(0x04, 4).unwrap(), 0x0000_FFFF);
        assert_eq!(hb.ro_writes(), 4);
        assert_eq!(hb.malformed(), 0);
    }

    /// Malformed access classes count: sizes outside {1,2,4} and
    /// ranges leaving the 256-byte config space answer `None`/drop
    /// and bump the malformed ledger on BOTH directions; in-range
    /// odd offsets are honest.
    #[test]
    fn host_bridge_malformed_accesses_counted() {
        let mut hb = PciHostBridge::new();
        assert_eq!(hb.cfg_read(0x00, 3), None);
        assert_eq!(hb.malformed(), 1);
        hb.cfg_write(0x00, 8, 0);
        assert_eq!(hb.malformed(), 2);
        assert_eq!(hb.cfg_read(0xFE, 4), None);
        assert_eq!(hb.malformed(), 3);
        hb.cfg_write(0xFC, 4, 0xFFFF_FFFF);
        assert_eq!(hb.malformed(), 3, "the last dword is in range");
        assert_eq!(
            hb.cfg_read(0xFC, 4).unwrap(),
            0xFFFF_FFFF,
            "0xFC sits in the writable PMC block"
        );
        assert_eq!(hb.ro_writes(), 0, "no RO lane was touched");
        // A read landing exactly on the boundary is honest.
        assert!(hb.cfg_read(0xFF, 1).is_some());
        assert_eq!(hb.malformed(), 3);
    }

    /// The guest's enumeration shape: `pci_sanity_check` scans devfn
    /// 0..255 on bus 0 and reads vendor/class per function -- the
    /// mounted topology answers at exactly 00:00.0, 00:02.0, 00:03.0,
    /// 00:04.0 in dev order and every other devfn reads Absent.
    #[test]
    fn guest_scan_enumerates_topology_in_dev_order() {
        let mut cf8 = PciCf8::new();
        let mut found: Vec<u8> = Vec::new();
        for dev in 0u8..32 {
            cf8.write(0, 4, addr(0, dev, 0, 0));
            if matches!(cf8.route(0), PciRoute::Function(..)) {
                found.push(dev);
            }
        }
        assert_eq!(
            found,
            vec![0, 2, 3, 4],
            "host bridge, blk, net, rng in order"
        );
        // Reads at each found slot resolve its identity bytes.
        cf8.write(0, 4, addr(0, 0, 0, 0));
        assert!(matches!(
            cf8.route(0),
            PciRoute::Function(PciFunc::HostBridge, 0)
        ));
    }

    /// The census type: every mechanism lane and outcome has a
    /// counter field, zeroed at construction.
    #[test]
    fn census_fields_zeroed() {
        let c = pcihost::PciCensus::default();
        assert_eq!(c.latch_writes, 0);
        assert_eq!(c.latch_reads, 0);
        assert_eq!(c.data_writes, 0);
        assert_eq!(c.data_reads, 0);
        assert_eq!(c.host + c.blk + c.net + c.rng + c.absent + c.disabled, 0);
    }

    /// The leg's wiring: latch/data arms partition ports, the decode
    /// shim routes all three functions, the census line and its
    /// halt-waypoint + end-of-run prints, and the sibling-pin needles
    /// that must survive verbatim.
    #[test]
    fn leg_wiring_and_source_anchors() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "pcihost::PciCf8::new()",
            "let mut w11_cf8 = pcihost::PciCf8::new()",
            "w11_cfg_decode(&w11_cf8",
            "w11_cf8.write(",
            "w11_cf8.read(",
            "pci_host.cfg_write(off, cfc_n, val)",
            "pci_host.cfg_read(off, cfc_n)",
            "let mut pci_host = pcihost::PciHostBridge::new()",
            "w13_pci.latch_writes += 1",
            "w13_pci.latch_reads += 1",
            "w13_pci.data_writes += 1",
            "w13_pci.data_reads += 1",
            "w13_pci.rng += 1",
            "w13_pci_census(&w13_pci, &pci_host)",
            "pci_slot == pcihost::HOST_SLOT",
            "[vmm_smoke] w13 pci done: cf8_wr=",
            "w13 pci host-bridge present: pci 00:00.0 id 0x1237",
            // The sibling-pin surfaces that must survive verbatim.
            "w11_cfg_decode",
            "PCI_CONFIG_ADDR_PORT",
            "PCI_CONFIG_DATA_PORT",
            "W11_PCI_DEVNO",
            "W12_PCI_DEVNO",
            "W13_PCI_DEVNO",
            "u64::from(pcihost::DEV_VIRTIO_BLK) == W11_PCI_DEVNO",
            "u64::from(pcihost::DEV_VIRTIO_RNG) == W13_PCI_DEVNO",
            "W12PciDev::Rng(&mut w13_rng)",
            "dev == 0",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        let boot = read_anchor(MOD_RS);
        assert!(
            boot.contains("pub mod pcihost;"),
            "boot/mod.rs missing the pcihost mount"
        );
        let model = read_anchor(PCIHOST_RS);
        for needle in [
            "pub struct PciCf8",
            "pub enum PciRoute",
            "pub enum PciFunc",
            "pub struct PciHostBridge",
            "pub struct PciCensus",
            "DEV_HOST_BRIDGE",
            "DEV_VIRTIO_BLK",
            "DEV_VIRTIO_NET",
            "DEV_VIRTIO_RNG",
            "HOST_VENDOR",
            "HOST_DEVICE",
            "HOST_CLASS",
            "HOST_SLOT",
            "fn writable",
            "fn route",
            "PciRoute::Absent",
            "PciRoute::Disabled",
        ] {
            assert!(model.contains(needle), "pcihost.rs missing {needle}");
        }
    }

    /// ADR + lane doc name the mechanism, the identity, the parked
    /// alternatives, and the corr-lane overlap verbatim.
    #[test]
    fn docs_name_contract_and_bounds() {
        let adr = read_anchor(ADR);
        for needle in [
            "0xCF8",
            "0xCFC",
            "CONFIG_ADDRESS",
            "CONFIG_DATA",
            "pci_sanity_check",
            "0x8086",
            "0x1237",
            "ECAM",
            "MCFG",
            "parked",
            "00:00.0",
            "0xFFFFFFFF",
        ] {
            assert!(
                adr.contains(needle),
                "W13_PCI_HOSTBRIDGE.md ADR missing {needle}"
            );
        }
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "0xCF8",
            "0xCFC",
            "pci 0000:00:00.0",
            "00:02.0",
            "00:03.0",
            "Absent",
            "0xFF",
            "parked",
            "corr-w13-virtio-rng",
            "w13 pci done",
        ] {
            assert!(
                doc.contains(needle),
                "W13_PCI_HOSTBRIDGE.md missing {needle}"
            );
        }
    }

    /// Lane bookkeeping: END ledger row, END lib.rs decl, own
    /// sidecar fields, TRACK-U census at the lane tip.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w13-pci-hostbridge |") || successor_admits(last_row));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w13_pci_hostbridge;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "feat/w13-pci-hostbridge", "GATES", "RESULT"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(
            rows, 583, /* Re-aim (w13-pci-hostbridge): +1 lane END row at fused tip */
            "TRACK-U row census drifted"
        );
    }
}
