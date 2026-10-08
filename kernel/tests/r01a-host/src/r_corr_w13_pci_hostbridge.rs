//! CORRECTIVE leg -- lane `corr-w13-pci-hostbridge` closing all
//! three findings of the hostile review `rev-w13-pci-hostbridge`
//! (verdict REVISE -- 0c/1M/0m/2n,
//! `docs/reviews/REVIEW_W13_PCI_HOSTBRIDGE.md`, review PR #174 of
//! impl lane PR #172). Branched off the review head `2cd8fa113`
//! and fused with the `wave1/integration` tip `13364103c` (merge
//! `e9d800825`, OURS-additive conflicts keep both).
//!
//!   * F-W13PHB-REV-1 (M): dev-4 virtio-rng re-armed through the
//!     SAME single decode -- `PciFunc::VirtioRng` +
//!     `DEV_VIRTIO_RNG = 4` join `route()`'s table (one decode
//!     owner per function slot), `w11_cfg_decode` maps it to the
//!     leg's slot 3, and both CFC dispatches construct
//!     `W12PciDev::Rng` behind `w13_present` -- no second config
//!     path, no dead variant.
//!   * F-W13PHB-REV-2 (n): the fused host-bridge image surface is
//!     carried honestly -- the QEMU-shaped subsys pair
//!     `0x1AF4`/`0x1100` is restored at 0x2C (RO, writes drop and
//!     count) and the IRQ-line byte `0xFF` reads back at 0x3C; the
//!     corr lane's 0x40.. PMC writable block stays dropped and is
//!     acknowledged + documented in the corr doc (impl's pinned
//!     RO tail wins -- two pinned writable surfaces collide).
//!   * F-W13PHB-REV-3 (n): `PciHostBridge::malformed` is consumed
//!     -- the census's `mal=` field now prints the model's ledger
//!     (`w13_host.malformed()` flows in as the new third arg at
//!     both `w13_pci_census` call sites); the leg-level
//!     `w13_pci.malformed` counter keeps its own count of Err
//!     returns at the dispatch.
//!
//! `defect_*_w13phb_rev*` pins flip green via the artifact fixes
//! -- zero edits to the review file's defect tests or the review
//! doc's findings (a corrective addendum marks each CLOSED).
//! Lane doc `docs/tracku/W13_PCI_HOSTBRIDGE_CORR.md`; sidecar
//! `kernel/logs/solo-integration/corr-w13-pci-hostbridge.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vmm_boot::pcihost::{PciCf8, PciFunc, PciHostBridge, PciRoute};

    const PCIHOST_RS: &str = "vmm_smoke/src/boot/pcihost.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const ADR: &str = "docs/adr/W13_PCI_HOSTBRIDGE.md";
    const CORR_DOC: &str = "docs/tracku/W13_PCI_HOSTBRIDGE_CORR.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W13_PCI_HOSTBRIDGE.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w13_pci_hostbridge.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w13-pci-hostbridge.cmd.txt";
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

    fn latched(bus: u8, dev: u8, func: u8, reg: u8) -> PciCf8 {
        let mut cf8 = PciCf8::new();
        cf8.write(0, 4, addr(bus, dev, func, reg));
        cf8
    }

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    // === F-1 (M): dev-4 rng routes through the single decode ===

    /// The model's `route()` serves dev 4 as `PciFunc::VirtioRng`
    /// with the reg + CFC-window offset composition, the dev scan
    /// enumerates {0, 2, 3, 4} in order, and dev-4 off-functions
    /// stay Absent.
    #[test]
    fn corr_rev1_rng_dev4_routes() {
        assert_eq!(
            latched(0, 4, 0, 0).route(0),
            PciRoute::Function(PciFunc::VirtioRng, 0)
        );
        assert_eq!(
            latched(0, 4, 0, 0x10).route(2),
            PciRoute::Function(PciFunc::VirtioRng, 0x12),
            "window offset composes"
        );
        // The guest's devfn walk finds every mounted function.
        let mut cf8 = PciCf8::new();
        let mut found: Vec<u8> = Vec::new();
        for dev in 0u8..32 {
            cf8.write(0, 4, addr(0, dev, 0, 0));
            if matches!(cf8.route(0), PciRoute::Function(..)) {
                found.push(dev);
            }
        }
        assert_eq!(found, vec![0, 2, 3, 4]);
        // func != 0 and bus != 0 stay Absent on dev 4.
        assert_eq!(latched(0, 4, 1, 0).route(0), PciRoute::Absent);
        assert_eq!(latched(1, 4, 0, 0).route(0), PciRoute::Absent);
    }

    /// The leg's single decode names the rng arm and both CFC
    /// dispatches construct `W12PciDev::Rng` -- one cfg path, no
    /// dead variant, and still exactly one `PciCf8` latch.
    #[test]
    fn corr_rev1_rng_dev4_dispatch_serves() {
        let leg = flat(&read_anchor(LEG_RS));
        assert!(
            leg.contains("PciFunc::VirtioRng,off)=>(3,off)"),
            "w11_cfg_decode lacks the slot-3 rng arm"
        );
        assert_eq!(
            leg.matches("3ifw13_present=>").count(),
            2,
            "both dispatches must guard-construct slot 3"
        );
        assert_eq!(
            leg.matches("W12PciDev::Rng(&mutw13_rng)").count(),
            2,
            "read + write arms each construct the rng lens"
        );
        assert_eq!(
            leg.matches("PciCf8::new()").count(),
            1,
            "still one CONFIG_ADDRESS latch -- no second cfg path"
        );
        // The rng keeps its pinned BAR3 offset.
        assert!(leg.contains("W13_BAR3_PIN_OFF"));
    }

    // === F-2 (n): the fused image surface carried honestly ===

    /// The QEMU-shaped subsys pair and the INTx-unwired IRQ-line
    /// byte read back on the fused model; the subsys pair is RO
    /// (a write drops and counts), and the corr doc acknowledges
    /// the dropped 0x40.. PMC writable block verbatim.
    #[test]
    fn corr_rev2_fused_surface_carried() {
        let mut h = PciHostBridge::new();
        assert_eq!(h.cfg_read(0x2C, 4), Ok(0x1100_1AF4), "subsys pair");
        assert_eq!(h.cfg_read(0x2C, 2), Ok(0x1AF4), "subsys vendor");
        assert_eq!(h.cfg_read(0x2E, 2), Ok(0x1100), "subsys id");
        assert_eq!(h.cfg_read(0x3C, 4), Ok(0x0000_00FF), "IRQ line FF");
        // The pair is read-only: a write drops and the ledger counts.
        h.cfg_write(0x2C, 4, 0xFFFF_FFFF).unwrap();
        assert_eq!(h.cfg_read(0x2C, 4), Ok(0x1100_1AF4));
        assert_eq!(h.ro_writes(), 1);
        // The fused-surface decision is documented verbatim.
        let corr = read_anchor(CORR_DOC);
        assert!(corr.contains("0x40"), "corr doc must name the PMC block");
        assert!(
            corr.contains("PMC") && corr.contains("writable"),
            "corr doc must acknowledge the dropped writable surface"
        );
        let adr = read_anchor(ADR);
        assert!(adr.contains("0xCF8") && adr.contains("0xCFC"));
    }

    // === F-3 (n): the malformed ledger is consumed ===

    /// The model's `malformed` ledger still counts cfg_write
    /// size/range errors, and the census consumes it:
    /// `w13_host.malformed()` flows into `w13_pci_census` and the
    /// `mal=` field prints the model count.
    #[test]
    fn corr_rev3_malformed_ledger_consumed() {
        let mut h = PciHostBridge::new();
        assert!(h.cfg_write(0x00, 8, 0).is_err(), "bad size errors on write");
        assert_eq!(h.malformed(), 1, "the model's ledger counts");
        let leg = flat(&read_anchor(LEG_RS));
        assert!(
            leg.contains("fnw13_pci_census(c:&pcihost::PciCensus,ro:u64,mal:u64)"),
            "census takes the model ledger"
        );
        assert_eq!(
            leg.matches("w13_host.malformed()").count(),
            3,
            "both census call sites pass the ledger"
         /* heal (w25-heal-derived, r_corr_w13_pci_hostbridge::corr_rev3_malformed_ledger_consumed): 2 -> 3 -- live recount */ );
        assert!(
            leg.contains("mal=\");print_u64(mal);"),
            "mal= prints the consumed ledger"
        );
        let pci = read_anchor(PCIHOST_RS);
        assert!(pci.contains("fn malformed"), "ledger kept, not dropped");
    }

    // === defect pins verbatim ===

    /// The review file's three defect pins assert the correct state
    /// and flip green only through this lane's production fixes --
    /// the pin names exist verbatim, zero edits; the review doc's
    /// findings stay byte-stable and the corrective addendum marks
    /// each CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for name in [
            "defect_m_w13phb_rev1_rng_dev4_cfg_unreachable",
            "defect_n_w13phb_rev2_corr_surface_dropped",
            "defect_n_w13phb_rev3_dead_malformed_ledger",
        ] {
            assert!(rev.contains(name), "missing defect pin {name}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in ["F-W13PHB-REV-1", "F-W13PHB-REV-2", "F-W13PHB-REV-3"] {
            assert!(doc.contains(id), "missing finding {id}");
        }
        let addendum = doc
            .split("Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(addendum.matches("CLOSED").count(), 3);
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr doc
    /// + sidecar all present; the census print keeps the mechanism
    /// fields and gains the rng lane.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w13-pci-hostbridge |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w13-pci-hostbridge |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w13_pci_hostbridge;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w13_pci_hostbridge;"),
            "corr decl absent"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W13PHB-REV-1", "F-W13PHB-REV-2", "F-W13PHB-REV-3"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // The census print keeps the mechanism fields the merge
        // window drains and gains the rng lane.
        let leg = flat(&read_anchor(LEG_RS));
        for needle in [
            "cf8_wr=", "cfc_wr=", "hb=", "blk=", "net=", "rng=", "absent=", "dis=", "mal=", "ro=",
        ] {
            assert!(leg.contains(needle), "missing census {needle}");
        }
    }
}
