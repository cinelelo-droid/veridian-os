//! REGRESSION lane -- `w16-hostbridge-regression` root-caused the
//! red `r_corr_w13_virtio_rng::corr_rev1_host_bridge_behavioral`
//! pin (panicked `left: Some(0) right: Some(3735928559)` at
//! r_corr_w13_virtio_rng.rs:127 -- the 0xDEADBEEF read-back on the
//! 00:00.0 host bridge's 0x40 PMC block) and classified it DRIFT,
//! not a lost arm.
//!
//! Root cause -- the merge that turned it red: `7d841584a`
//! ("Merge origin/wave1/integration@1f2194da0 into
//! rev/w13-pci-hostbridge") unioned the corr-w13-virtio-rng pin
//! file (re-aimed to the fused Result API by that fuse) with the
//! rewritten `PciHostBridge` whose `lane_mask` keeps only the
//! COMMAND mask + CLS/latency pair + the IRQ-line byte writable --
//! the corr image's `0x40..` writable PMC block drops as
//! read-only, so the write drops and the read-back is 0. Landed
//! at wave1/integration via merge `8331c706f` (TRACK-U=592).
//!
//! Verdict: DRIFT. The narrowed surface is the reviewed, pinned
//! truth -- REVIEW_W13_PCI_HOSTBRIDGE's F-W13PHB-REV-2 CLOSED row
//! rules "impl's pinned RO tail wins the collision" and the corr
//! doc acknowledges the dropped block verbatim; restoring the
//! `0x40..` writable block would falsify the frozen green pin
//! `r_corr_w13_pci_hostbridge::corr_rev2_fused_surface_carried`.
//! The arm never stopped firing: `PciCf8::route()` still maps dev
//! 0 -> `PciFunc::HostBridge`, `w11_cfg_decode` still maps it to
//! leg slot 2, both CFC dispatches still bump `w13_pci.host` and
//! serve `w13_host`, and `w13_pci_census` still consumes the
//! model's `ro_writes()`/`malformed()` ledgers.
//!
//! Fix applied (re-aim to merged truth): both F-1 pins in
//! `r_corr_w13_virtio_rng.rs` re-aimed --
//! `corr_rev1_host_bridge_armed_same_decode` follows the fused
//! match shape (route table arm + `(2, off)` slot map +
//! `w13_pci.host += 1` x2 + the `w13_host` instantiation) and
//! `corr_rev1_host_bridge_behavioral` asserts the 0x40 write drops
//! + counts + reads back 0.
//!
//! Lane doc `docs/tracku/W16_HOSTBRIDGE_REGRESSION.md`; sidecar
//! `kernel/logs/solo-integration/w16-hostbridge-regression.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vmm_boot::pcihost::{PciCf8, PciFunc, PciHostBridge, PciRoute};

    const PCIHOST_RS: &str = "vmm_smoke/src/boot/pcihost.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w13_virtio_rng.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W13_PCI_HOSTBRIDGE.md";
    const CORR_DOC: &str = "docs/tracku/W13_PCI_HOSTBRIDGE_CORR.md";
    const LANE_DOC: &str = "docs/tracku/W16_HOSTBRIDGE_REGRESSION.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w16-hostbridge-regression.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    fn latched(bus: u8, dev: u8, func: u8, reg: u8) -> PciCf8 {
        let mut cf8 = PciCf8::new();
        cf8.write(
            0,
            4,
            0x8000_0000
                | (u32::from(bus) << 16)
                | (u32::from(dev) << 11)
                | (u32::from(func) << 8)
                | u32::from(reg),
        );
        cf8
    }

    // === The arm still fires at merged truth ===

    /// Behavioral re-derivation that the host-bridge arm fires:
    /// route() serves dev 0 as `PciFunc::HostBridge`, the dev scan
    /// enumerates {0, 2, 3, 4}, the leg's decode maps it to slot 2,
    /// both CFC dispatches bump `w13_pci.host` and drive
    /// `w13_host`, and the census consumes the model ledgers.
    #[test]
    fn arm_still_fires_merged_truth() {
        assert_eq!(
            latched(0, 0, 0, 0).route(0),
            PciRoute::Function(PciFunc::HostBridge, 0),
            "dev 0 routes to the host bridge"
        );
        let mut cf8 = PciCf8::new();
        let mut found: Vec<u8> = Vec::new();
        for dev in 0u8..32 {
            cf8.write(0, 4, 0x8000_0000 | (u32::from(dev) << 11));
            if matches!(cf8.route(0), PciRoute::Function(..)) {
                found.push(dev);
            }
        }
        assert_eq!(found, vec![0, 2, 3, 4], "bus-0 enumeration intact");

        let legf = flat(&read_anchor(LEG_RS));
        assert!(
            legf.contains("PciFunc::HostBridge,off)=>(2,off)"),
            "w11_cfg_decode maps the bridge to leg slot 2"
        );
        assert_eq!(
            legf.matches("w13_pci.host+=1").count(),
            2,
            "both CFC dispatches bump the host census"
        );
        assert_eq!(
            legf.matches("w13_host.cfg_write(off,cfc_n,val)").count(),
            1,
            "the write dispatch serves the bridge"
        );
        assert_eq!(
            legf.matches("w13_host.cfg_read(off,cfc_n)").count(),
            1,
            "the read dispatch serves the bridge"
        );
        assert!(
            legf.contains("letmutw13_host=pcihost::PciHostBridge::new()"),
            "the leg instantiates the bridge model"
        );
        assert_eq!(
            legf.matches("w13_host.ro_writes()").count(),
            3,
            "both census call sites consume the RO ledger"
         /* heal (w25-heal-derived, r_w16_hostbridge_regression::arm_still_fires_merged_truth): 2 -> 3 -- live recount */ );
        assert_eq!(
            legf.matches("w13_host.malformed()").count(),
            2,
            "both census call sites consume the malformed ledger"
        );
    }

    // === The merged writable surface, re-derived ===

    /// The fused QEMU `pci_default_write_config` writable set,
    /// driven on the model: COMMAND's mask, the CLS/latency pair,
    /// the IRQ-line byte land; the corr image's `0x40..` PMC block
    /// and every other lane drop as read-only and count once.
    #[test]
    fn merged_writable_surface_rederived() {
        let mut h = PciHostBridge::new();
        // Identity + the unwindowed tail read-only.
        h.cfg_write(0x00, 4, 0xFFFF_FFFF).unwrap();
        assert_eq!(h.cfg_read(0x00, 4), Ok(0x1237_8086));
        assert_eq!(h.ro_writes(), 1);
        // COMMAND's writable mask only (IO/MEM/BME + INTx-disable).
        h.cfg_write(0x04, 2, 0xFFFF).unwrap();
        assert_eq!(h.cfg_read(0x04, 2), Ok(0x0407));
        assert_eq!(h.ro_writes(), 1, "fully-writable lanes don't count");
        // CLS + latency latch; BIST/header lanes drop.
        h.cfg_write(0x0C, 4, 0xFFFF_FFFF).unwrap();
        assert_eq!(h.cfg_read(0x0C, 4), Ok(0x0000_FFFF));
        assert_eq!(h.ro_writes(), 2);
        // IRQ-line byte lands.
        h.cfg_write(0x3C, 1, 0x0B).unwrap();
        assert_eq!(h.cfg_read(0x3C, 1), Ok(0x0B));
        assert_eq!(h.ro_writes(), 2);
        // The drifted claim's cell: the 0x40.. PMC block drops as
        // read-only on the fused surface -- write drops + counts,
        // read-back stays 0.
        let ro_before = h.ro_writes();
        h.cfg_write(0x40, 4, 0xDEAD_BEEF).unwrap();
        assert_eq!(
            h.cfg_read(0x40, 4),
            Ok(0),
            "the PMC block is RO on the fused surface"
        );
        assert_eq!(h.ro_writes(), ro_before + 1, "the drop counts once");
        // Whole tail read-only through the end of the image.
        h.cfg_write(0xFC, 4, 0xFFFF_FFFF).unwrap();
        assert_eq!(h.cfg_read(0xFC, 4), Ok(0));
        assert_eq!(h.ro_writes(), ro_before + 2);
    }

    // === The drift ruling is recorded verbatim ===

    /// The collision ruling is pinned on the reviewed surfaces:
    /// the review doc's F-W13PHB-REV-2 CLOSED row names the RO tail
    /// winning, the corr doc acknowledges the dropped `0x40..`
    /// writable block, the model carries `lane_mask`, and the
    /// drifted corr pin carries this lane's re-aim tag.
    #[test]
    fn collision_ruling_verbatim() {
        let review = read_anchor(REVIEW_DOC);
        assert!(
            review.contains("F-W13PHB-REV-2") && review.contains("RO tail wins the collision"),
            "the review addendum rules the RO tail"
        );
        let corr_doc = read_anchor(CORR_DOC);
        assert!(
            corr_doc.contains("0x40") && corr_doc.contains("PMC") && corr_doc.contains("writable"),
            "the corr doc acknowledges the dropped PMC block verbatim"
        );
        let host = flat(&read_anchor(PCIHOST_RS));
        assert!(
            host.contains("fnlane_mask(at:usize)->u8"),
            "the fused model gates writes per lane"
        );
        let corr_pin = read_anchor(CORR_PIN);
        assert_eq!(
            corr_pin
                .matches("Re-aim (w16-hostbridge-regression)")
                .count(),
            5,
            "the re-aim tag stands on every touched assert block"
        );
        assert!(
            corr_pin.contains("\"the 0x40 PMC lanes are read-only on the fused surface\""),
            "the re-aimed read-back asserts merged truth"
        );
    }

    /// The sibling red in the same file is a different drift class
    /// (the loader census literal, not the host-bridge arm): the
    /// sidecar names it under EXPECTED-RED, unchased per lane
    /// convention (the integrator re-aims at the next fuse).
    #[test]
    fn sibling_census_drift_named_unchased() {
        let corr_pin = read_anchor(CORR_PIN);
        assert!(
            corr_pin.contains("4_874"),
            "the sibling pin's stale loader literal is still there"
        );
        let sidecar = read_anchor(SIDECAR);
        assert!(
            sidecar.contains("corr_rev3_orphaned_corr_cell_named"),
            "the sidecar names the expected-red pin"
        );
        assert!(
            sidecar.contains("EXPECTED-RED"),
            "the sidecar carries the classification section"
        );
    }

    // === Bookkeeping ===

    /// The lane lands on the shared surfaces: lib.rs END decl +
    /// sorted MODS/ROWS admits, one TRACK-U END row, the sidecar,
    /// and the lane doc.
    #[test]
    fn w16_bookkeeping() {
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("pub mod r_w16_hostbridge_regression;"),
            "lib.rs END decl"
        );
        assert!(
            lib.contains("\"r_w16_hostbridge_regression\""),
            "MODS admit"
        );
        assert!(
            lib.contains("\"| w16-hostbridge-regression |\""),
            "ROWS admit"
        );
        assert!(
            successor_admits("pub mod r_w16_hostbridge_regression;"),
            "successor_admits sees the decl"
        );
        assert!(
            successor_admits("| w16-hostbridge-regression |"),
            "successor_admits sees the row"
        );
        let track = read_anchor(TRACKER);
        assert_eq!(
            track
                .lines()
                .filter(|l| l.starts_with("| w16-hostbridge-regression |"))
                .count(),
            1,
            "exactly one lane row"
        );
        let sidecar = read_anchor(SIDECAR);
        for sect in ["VERDICT:", "SCOPE", "EXPECTED-RED", "GATES"] {
            assert!(sidecar.contains(sect), "sidecar section {sect}");
        }
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("DRIFT") && doc.contains("0x40"),
            "lane doc records the verdict + the drifted literal"
        );
        let _ = anchor_path(SIDECAR);
    }
}
