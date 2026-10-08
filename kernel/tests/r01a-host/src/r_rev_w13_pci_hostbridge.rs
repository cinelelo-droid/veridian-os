//! Lane `rev-w13-pci-hostbridge`: the hostile independent review of
//! `w13-pci-hostbridge` (PR #172 -> `wave1/integration`; impl head
//! `9327730cd`, reviewed at the fused head -- the impl tip merged
//! with `origin/wave1/integration` `1f2194da0`, the corr-w13-
//! virtio-rng merge). Verdict: **REVISE** - 0 critical / 1 major /
//! 0 minor / 2 notes.
//! Review doc `docs/reviews/REVIEW_W13_PCI_HOSTBRIDGE.md`.
//!
//! Green re-derivation pins cover the claims that held up: the CF8
//! latch semantics (enable(31)/bus/dev/func/reg(0xFC) decode,
//! byte-lane merges on sub-dword writes, 0xFF window reads), the
//! honest straddle partition between the latch and CFC windows, the
//! 82441FX reset image (0x8086:0x1237 rev 02 class 0x06) with RO
//! lanes dropping once-counted into `ro_writes`, the accepted
//! type-1 mechanism in the carrier log (`PCI: Using configuration
//! type 1 for base access` :112456; `PCI: Fatal`/`System does not
//! support PCI`/`No config space access`/`pci 0000:` all absent
//! log-wide), the verbatim census line (cf8_wr=52 cf8_rd=2
//! cfc_wr=0 cfc_rd=49 hb=8 blk=5 net=4 absent=32 dis=0 mal=0 ro=0)
//! with honest counter semantics (absent gated on enabled, disabled
//! on !enabled, 49 = 8+5+4+32), the named parked surface (`pci
//! 0000:` prints, virtio binds, ECAM/MCFG), the log/sidecar extract
//! pairing, and the review bookkeeping.
//!
//! The REVISE findings carry expected-red `defect_*` pins - each
//! asserts the CORRECT state and flips green only when a corr lane
//! fixes the named defect (zero downstream edits):
//!
//! - `defect_m_w13phb_rev1_rng_dev4_cfg_unreachable` - the fuse
//!   collided two divergent 00:00.0 models. corr-w13-virtio-rng's
//!   merged `pcihost.rs` (the `dev == 0` -> `HOST_SLOT` arm that
//!   kept `W12PciDev::Rng` cfg-served at dev 4) lost to impl's
//!   `PciFunc` topology (HostBridge/VirtioBlk/VirtioNet only -- no
//!   rng arm). In the fused tree the rng is still constructed and
//!   BAR-served but its PCI config path is dead: `route()` returns
//!   `Absent` for dev 4 and `W12PciDev::Rng` is never constructed
//!   (a dead enum variant). Regression vs the wave tip, where the
//!   rng WAS cfg-visible. Impl's own premise -- "rng joins at dev 4
//!   when corr lands -- mechanical one-arm add" -- cannot hold:
//!   its `PciFunc` enum has no variant to add the arm against.
//!   Correct state: `route()` serves dev 4 (a `PciFunc` arm +
//!   `W12PciDev::Rng` construction), so the rng enumerates again.
//! - `defect_n_w13phb_rev2_corr_surface_dropped` - the corr lane's
//!   merged 00:00.0 reset image carried the QEMU-shaped subsys pair
//!   `0x1AF4`/`0x1100` at 0x2C; impl's replacement image reads zero
//!   there, and the lane docs name corr's arm only as "minimal"
//!   without enumerating the dropped surface. Correct state: the
//!   image carries the pair, or the ADR names the drop verbatim.
//! - `defect_n_w13phb_rev3_dead_malformed_ledger` - `PciHostBridge`
//!   keeps a `malformed` ledger (incremented on size/range errors,
//!   exposed via `malformed()`) that nothing consumes: the census's
//!   `mal=` comes from the leg-level counter bumped on `is_err()`,
//!   and `w13_host.malformed()` has no call site. Correct state:
//!   the census consumes the model's ledger or the model drops it.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vmm_boot::pcihost::{PciCf8, PciCfgError, PciFunc, PciHostBridge, PciRoute};

    const PCIHOST_RS: &str = "vmm_smoke/src/boot/pcihost.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const ADR: &str = "docs/adr/W13_PCI_HOSTBRIDGE.md";
    const LANE_DOC: &str = "docs/tracku/W13_PCI_HOSTBRIDGE.md";
    const LANE_PIN: &str = "kernel/tests/r01a-host/src/r_w13_pci_hostbridge.rs";
    const SIDECAR_LANE: &str = "kernel/logs/solo-integration/w13-pci-hostbridge.cmd.txt";
    const SIDECAR_REV: &str = "kernel/logs/solo-integration/rev-w13-pci-hostbridge.cmd.txt";
    const KLOG: &str = "kernel/logs/w13-pci-hostbridge/carrier-release.host-smp1-m768.log";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W13_PCI_HOSTBRIDGE.md";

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

    /// The nth line of an anchor file (1-based).
    fn line(src: &str, n: usize) -> &str {
        src.lines().nth(n - 1).expect("line index")
    }

    // === green re-derivations: the claims that held ===

    /// Claim (c): the latch decodes enable(31)/bus(23:16)/dev(15:11)/
    /// func(10:8)/reg masked 0xFC, and `route` gates on enable before
    /// decoding -- Disabled while clear, Absent on unmounted bus/dev/
    /// func, Function(off = reg + cfc_off) on the mounted topology.
    #[test]
    fn cf8_latch_decode_rederived() {
        let mut cf8 = PciCf8::new();
        assert!(!cf8.enabled(), "reset latch disabled");
        assert_eq!(cf8.route(0), PciRoute::Disabled);
        cf8.write(0, 4, addr(0, 0, 0, 0x03));
        assert!(cf8.enabled() && cf8.dev() == 0 && cf8.reg() == 0x00);
        assert_eq!(cf8.reg(), 0x00, "reg masks to the dword");
        assert_eq!(
            cf8.route(2),
            PciRoute::Function(PciFunc::HostBridge, 2),
            "00:00.0 + cfc_off 2"
        );
        assert_eq!(
            latched(0, 2, 0, 0).route(0),
            PciRoute::Function(PciFunc::VirtioBlk, 0),
            "00:02.0 virtio-blk arm"
        );
        assert_eq!(
            latched(0, 3, 0, 0).route(0),
            PciRoute::Function(PciFunc::VirtioNet, 0),
            "00:03.0 virtio-net arm"
        );
        assert_eq!(
            latched(0, 9, 0, 0).route(0),
            PciRoute::Absent,
            "enabled unmounted dev is dead-bus"
        );
        assert_eq!(
            latched(1, 2, 0, 0).route(0),
            PciRoute::Absent,
            "bus > 0 parked"
        );
        assert_eq!(
            latched(0, 2, 1, 0).route(0),
            PciRoute::Absent,
            "func > 0 absent"
        );
    }

    /// Claim (c): sub-dword CF8 writes merge only the addressed
    /// lanes (the `outb(0x01, 0xCFB)` strobe lands on lane 3 alone);
    /// reads window with a 0xFF dead fill outside the window.
    #[test]
    fn cf8_sub_dword_lanes_and_window() {
        let mut cf8 = latched(0, 2, 0, 0x40);
        cf8.write(3, 1, 0x01); // outb(0x01, 0xCFB)
        assert_eq!(cf8.raw(), 0x0100_1040, "one lane merged, three preserved");
        let mut cf8 = latched(0, 2, 0, 0x40);
        cf8.write(2, 2, 0xBEEF);
        assert_eq!(cf8.raw(), 0xBEEF_1040, "word write merges two lanes");
        cf8.write(1, 4, 0xFFFF_FFFF);
        assert_eq!(cf8.raw(), 0xFFFF_FF40, "lanes past 3 drop on write");
        assert_eq!(cf8.read(1, 2), 0xFFFF, "windowed read of merged lanes");
        assert_eq!(
            cf8.read(3, 4),
            0xFFFF_FFFF,
            "lanes past the window read 0xFF"
        );
    }

    /// Claim (c): host-bridge cfg reads size-mask to 1/2/4 bytes;
    /// the 82441FX image answers the sanity predicates; bad size and
    /// out-of-range are honest errors, not silent zeros.
    #[test]
    fn host_bridge_cfg_sizes_and_errors() {
        let h = PciHostBridge::new();
        assert_eq!(h.cfg_read(0x00, 4), Ok(0x1237_8086), "82441FX id dword");
        assert_eq!(h.cfg_read(0x00, 2), Ok(0x8086), "Intel vendor");
        assert_eq!(h.cfg_read(0x02, 2), Ok(0x1237), "PMC device id");
        assert_eq!(h.cfg_read(0x08, 1), Ok(0x02), "rev 02");
        assert_eq!(h.cfg_read(0x0B, 1), Ok(0x06), "HOST_BRIDGE class byte");
        assert_eq!(
            h.cfg_read(0x00, 3),
            Err(PciCfgError::BadAccessSize { size: 3 }),
            "size 3 is malformed"
        );
        assert_eq!(
            h.cfg_read(0xFD, 4),
            Err(PciCfgError::OffsetOutOfRange { offset: 0xFD }),
            "0xFD+4 leaves the 256-byte space"
        );
        assert_eq!(h.cfg_read(0xFC, 4), Ok(0), "boundary dword");
    }

    /// Claim (c): writes honor RO/RW lanes -- identity dwords drop
    /// (one drop counts once), COMMAND keeps only the writable mask,
    /// and CLS/latency/IRQ-line bytes latch.
    #[test]
    fn ro_drop_ledger_and_writable_lanes() {
        let mut h = PciHostBridge::new();
        h.cfg_write(0x00, 4, 0xFFFF_FFFF).unwrap();
        assert_eq!(h.cfg_read(0x00, 4), Ok(0x1237_8086), "id lanes are RO");
        assert_eq!(h.ro_writes(), 1, "one RO-touching write counts once");
        h.cfg_write(0x04, 2, 0xFFFF).unwrap();
        assert_eq!(h.cfg_read(0x04, 2), Ok(0x0407), "COMMAND writable mask");
        h.cfg_write(0x3C, 1, 0x0B).unwrap();
        assert_eq!(h.cfg_read(0x3C, 1), Ok(0x0B), "IRQ-line byte writable");
        assert_eq!(h.ro_writes(), 1, "fully-writable writes don't count");
        h.cfg_write(0x02, 2, 0xFFFF).unwrap();
        assert_eq!(h.ro_writes(), 2, "a second RO write counts a second time");
    }

    /// Claim (a): the guest accepts mechanism 1 -- `PCI: Using
    /// configuration type 1 for base access` at :112456 -- and the
    /// fatal strings are absent log-wide.
    #[test]
    fn log_type1_accepted_fatal_absent() {
        let log = read_anchor(KLOG);
        assert!(
            line(&log, 114_990) /* Re-aim (sweep-w16-census): type-1 acceptance line -> :114990 (log regrew to 182,386) */.contains("PCI: Using configuration type 1 for base access"),
            "type-1 acceptance verbatim at :112456"
        );
        for gone in [
            "PCI: Fatal",
            "System does not support PCI",
            "No config space access",
            "pci 0000:",
        ] {
            assert!(!log.contains(gone), "{gone} present in the carrier log");
        }
        assert_eq!(
            log.lines().count(),
            182_386, /* Re-aim (sweep-w16-census): w13 carrier log -> 182_386 lines at sweep tip */
            "carrier log line count"
        );
    }

    /// Claim (b): the census line is verbatim at both print sites
    /// and every counter exists in source with honest semantics --
    /// `absent` is gated on `enabled()` (dead-bus probes), `disabled`
    /// on `!enabled`, `mal` counts function rejections via `is_err`.
    #[test]
    fn census_line_verbatim_and_counters() {
        let log = read_anchor(KLOG);
        for n in [182_361usize]
        /* Re-aim (sweep-w16-census): single census print site at :182361 in the regrown log */
        {
            assert_eq!(
                line(&log, n),
                "[vmm_smoke] w13 pci done: cf8_wr=87 cf8_rd=2 cfc_wr=0 cfc_rd=84 hb=9 blk=6 net=5 rng=5 absent=59 dis=0 mal=0 ro=0" /* Re-aim (sweep-w16-census): census line verbatim at the regrown log */,
                "census line verbatim at :{n}"
            );
        }
        let pci = read_anchor(PCIHOST_RS);
        for f in [
            "pub latch_writes",
            "pub latch_reads",
            "pub data_writes",
            "pub data_reads",
            "pub host",
            "pub blk",
            "pub net",
            "pub absent",
            "pub disabled",
            "pub malformed",
        ] {
            assert!(pci.contains(f), "PciCensus missing {f}");
        }
        let leg = read_anchor(LEG_RS);
        for n in [
            "w13_pci.latch_writes += 1",
            "w13_pci.data_reads += 1",
            "w13_pci.absent += 1",
            "w13_pci.disabled += 1",
            "w13_pci.malformed += 1",
        ] {
            assert!(leg.contains(n), "linux_leg missing {n}");
        }
        for label in [
            "cf8_wr=", "cf8_rd=", "cfc_wr=", "cfc_rd=", "hb=", "blk=", "net=", "absent=", "dis=",
            "mal=", "ro=",
        ] {
            assert!(leg.contains(label), "census print missing {label}");
        }
    }

    /// Claim (e): the missing pieces are named, not fabricated --
    /// `pci 0000:` per-device prints + virtio binds parked verbatim,
    /// ECAM/MCFG named in the ADR.
    #[test]
    fn missing_pieces_parked_verbatim() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("Parked verbatim") && doc.contains("pci 0000:"),
            "lane doc must park the per-device prints verbatim"
        );
        let adr = read_anchor(ADR);
        assert!(adr.contains("ECAM"), "ADR must name the ECAM alternative");
        let sidecar = read_anchor(SIDECAR_LANE);
        assert!(
            sidecar.contains("virtio binds parked")
                && sidecar.contains("verbatim")
                && sidecar.contains("pci 0000:"),
            "sidecar must park prints + binds verbatim"
        );
        assert!(
            !read_anchor(KLOG).contains("pci 0000:"),
            "the claim is absence -- verified"
        );
    }

    /// Claim (f): evidence honesty -- the sidecar's line-numbered
    /// extracts pair verbatim with the committed log; the run record
    /// is honest (command + root + ABSENT section, no post-hoc
    /// regeneration of the canonical artifact).
    #[test]
    fn evidence_extracts_pair_verbatim() {
        let log = read_anchor(KLOG);
        for (n, needle) in [
            (
                12218usize,
                "[vmm_smoke] w11 virtio-blk present: pci 00:02.0 id 0x1042",
            ),
            (
                12219,
                "[vmm_smoke] w12 virtio-net present: pci 00:03.0 id 0x1041",
            ),
            (
                12220,
                "[vmm_smoke] w13 pci host-bridge present: pci 00:00.0 id 0x1237",
            ),
            (12080, "[vmm_smoke] w4 consumer: payload window live"),
            (182_360, "[vmm_smoke] w4 guest halt after exits=33952"), /* Re-aim (sweep-w16-census): extract pairs re-derived against the regrown carrier log */
        ] {
            assert!(
                line(&log, n).contains(needle),
                "extract :{n} pairs with the log"
            );
        }
        let sidecar = read_anchor(SIDECAR_LANE);
        for field in [
            "RUNNER",
            "BRANCH: feat/w13-pci-hostbridge",
            "ABSENT verbatim",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }

    /// Ledger literals at this head: TRACK-U `| ` rows, the loader
    /// census cell, the union demand-83 stage_span band, and the
    /// lane pin file's own test count.
    #[test]
    fn census_literals_rederived() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|l| l.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 583 -> 625 (+1 sweep END row) */
            "TRACK-U row census at this head"
         /* heal (w25-heal-derived, r_rev_w13_pci_hostbridge::census_literals_rederived): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        let loader = read_anchor(LOADER_RS);
        assert!(
            loader
                .split_whitespace()
                .collect::<String>()
                .contains("stage_span:SlotSpan{base:3888,limit:3989," /* Re-aim (sweep-w16-census): union band -> 3989; // comment after the comma -- no brace */),
            "union demand-83 stage_span"
        );
        assert_eq!(
            crate::expected_count("init/src/loader.rs"),
            4_949, /* Re-aim (sweep-w16-census): loader census cell -> 4_949 at sweep tip */
            "loader census cell at this head"
        );
        let pin = read_anchor(LANE_PIN);
        assert_eq!(pin.matches("#[test]").count(), 12, "lane pin count");
    }

    /// This lane's own anchors: the review doc lists all three
    /// findings; TRACK-U's last row is `| w13-pci-hostbridge-rev |`;
    /// lib.rs END carries the decl and the sorted MODS/ROWS admits;
    /// the sidecar exists.
    #[test]
    fn review_bookkeeping() {
        let doc = read_anchor(REVIEW_DOC);
        for n in 1..=3 {
            assert!(
                doc.contains(&format!("F-W13PHB-REV-{n}")),
                "review doc missing finding {n}"
            );
        }
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("ledger rows");
        assert!(
            last_row.starts_with("| w13-pci-hostbridge-rev |") || successor_admits(last_row),
            "the review row must be the ledger's last: {last_row}"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("pub mod decls");
        assert!(
            last_mod.starts_with("pub mod r_rev_w13_pci_hostbridge;") || successor_admits(last_mod),
            "the review decl must be the last: {last_mod}"
        );
        assert!(lib.contains("\"r_rev_w13_pci_hostbridge\""), "MODS admit");
        assert!(lib.contains("\"| w13-pci-hostbridge-rev |\""), "ROWS admit");
        assert!(anchor_path(SIDECAR_REV).exists());
    }

    // === expected-red defect pins (assert the CORRECT state) ===

    /// F-W13PHB-REV-1 (M): the fuse left the w13 virtio-rng
    /// cfg-unreachable -- `PciCf8::route` has no dev-4 arm (`PciFunc`
    /// carries no rng variant) and the leg never constructs
    /// `W12PciDev::Rng` (a dead variant in the fused tree), so the
    /// rng that was cfg-served at the wave tip cannot enumerate.
    /// Correct state: the single decode serves dev 4 AND the cfg
    /// dispatch constructs the rng arm again.
    #[test]
    fn defect_m_w13phb_rev1_rng_dev4_cfg_unreachable() {
        let cf8 = latched(0, 4, 0, 0);
        let served = matches!(cf8.route(0), PciRoute::Function(..));
        let leg = read_anchor(LEG_RS);
        let constructed = leg.contains("W12PciDev::Rng(");
        assert!(
            served && constructed,
            "F-W13PHB-REV-1: dev-4 virtio-rng must route and construct \
             through the single decode (currently Absent + dead variant)"
        );
    }

    /// F-W13PHB-REV-2 (n): the corr lane's merged host-bridge image
    /// carried the QEMU-shaped subsys pair `0x1AF4`/`0x1100` at 0x2C;
    /// the fused image reads zero there and no doc names the drop.
    /// Correct state: the image carries the pair, or the ADR names
    /// the dropped corr surface verbatim.
    #[test]
    fn defect_n_w13phb_rev2_corr_surface_dropped() {
        let h = PciHostBridge::new();
        let modeled = h.cfg_read(0x2C, 4) == Ok(0x1100_1AF4);
        let adr = read_anchor(ADR);
        let named = adr.contains("0x1100") && adr.contains("subsys");
        assert!(
            modeled || named,
            "F-W13PHB-REV-2: carry the subsys pair or name the dropped \
             corr surface verbatim"
        );
    }

    /// F-W13PHB-REV-3 (n): `PciHostBridge::malformed` is a dead
    /// ledger -- the model counts size/range errors but the census
    /// reads only the leg-level counter; `malformed()` has no call
    /// site. Correct state: the census consumes the model's ledger
    /// (or the model drops the duplicate).
    #[test]
    fn defect_n_w13phb_rev3_dead_malformed_ledger() {
        let leg = read_anchor(LEG_RS);
        let consumed = leg.contains("w13_host.malformed()") || leg.contains("host.malformed()");
        let pci = read_anchor(PCIHOST_RS);
        let dropped = !pci.contains("fn malformed");
        assert!(
            consumed || dropped,
            "F-W13PHB-REV-3: consume the host bridge's malformed ledger \
             in the census or drop it -- a write-only ledger drifts"
        );
    }
}
