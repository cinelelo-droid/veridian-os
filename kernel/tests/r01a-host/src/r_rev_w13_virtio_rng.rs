//! Lane `rev-w13-virtio-rng`: the hostile independent review of
//! `w13-virtio-rng` (PR #165 -> `wave1/integration`; lane head
//! `5bdada383`, the lane tip already fused with the wave tip;
//! reviewed at that head). Verdict: **REVISE** - 0 critical /
//! 1 major / 0 minor / 2 notes.
//! Review doc `docs/reviews/REVIEW_W13_VIRTIO_RNG.md`.
//!
//! Green re-derivation pins cover the claims that held up: the
//! merge surface + zero kernel/src bytes, the PCI identity +
//! empty-devcfg contract (0x1044/0x1AF4/rev 1/class 0xFF/subsys
//! 0x0044/`NUM_QUEUES` 1), the fill/drain semantics against the
//! shared engine (whole-chain writable gate, malformed chains
//! counted not crashed, empty-idle, honest short-fill, indirect
//! fill, reset recovery), the verbatim-named deterministic
//! xorshift64* entropy (seed `0x5713_5EED_D11C_E47E`, no urandom/
//! hardware-entropy path), the single merged MSI-X Inject door
//! with INTx unwired per bound, the carrier-log verbatim chain
//! (206,195 lines; the three `[vmm_smoke] ... present:` prints at
//! 5148/5149/5150 VMM-side; `Calibrating delay loop (skipped)`
//! :67923; the guest's pci_direct_probe run + `PCI: Fatal: No
//! config space access function found` :110792 + `PCI: System does
//! not support PCI` :126706; OOM panic :204321; w9 park census
//! :204877 terminal), the stage_span re-measure on the built union
//! ELF (78 PT_LOAD + 4 stack + DDENV = demand 83, band 3971), the
//! 17-pin non-vacuity recheck, and the review bookkeeping.
//!
//! The REVISE findings carry expected-red `defect_*` pins - each
//! asserts the CORRECT state and flips green only when a corr lane
//! fixes the named defect (zero downstream edits):
//!
//! - `defect_m_w13vr_rev1_host_bridge_bound_unnamed` - the lane
//!   doc's blocker (a) claims the boot "parks at the OOM frontier
//!   before enumerating" and the sidecar diagnoses the PCI tail as
//!   the bridge answering cfg cycles "VMM-side only". The committed
//!   carrier log contradicts both: the guest ran pci_direct_probe
//!   (557 CF8 latches + ~551 data-port reads = pci_sanity_check's
//!   devfn scan; both inl(0xCF8) read-backs succeeded), and the
//!   probe failed because `w11_cfg_decode` maps only devs 2/3/4 -
//!   00:00.0 (where a host bridge must sit) decodes to the dead-bus
//!   default, so pci_sanity_check finds no HOST_BRIDGE/VGA class
//!   and no Intel/Compaq vendor and raw_pci_ops stays NULL. No
//!   virtio function (blk/net/rng) can ever enumerate. Correct
//!   state: the leg models a dev-0 host-bridge arm, or the lane
//!   doc + sidecar name the unmodeled-host-bridge bound verbatim.
//! - `defect_n_w13vr_rev2_tracku_pin_count` - the lane's TRACK-U
//!   row claims "16 tests"; `r_w13_virtio_rng.rs` carries 17
//!   `#[test]`s (the sidecar's own EVIDENCE tail lists 17).
//!   Correct state: the census cell says 17.
//! - `defect_n_w13vr_rev3_orphaned_corr_loader_cell` - the lane's
//!   4_860 -> 4_865 loader re-aim staled
//!   `r_corr_w13_uart16550_rx::corr_rev3_orphaned_w4_cell_named`
//!   (asserts `expected_count("init/src/loader.rs") == 4_860`) -
//!   red at this tip - while SIBLING DRIFT names only the `r_rev`
//!   twin's cells. Correct state: the sidecar names the orphan.

#[cfg(test)]
mod tests {
    use super::super::r31_2::host::{
        post_avail, put_desc, put_gdesc, put_msix_entry, ram, Geom, G0, IO_BASE, MSIX_BASE,
        NOTIFY_BASE, QMAX, RAM_LEN,
    };
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vmm_virtio::guestmem::GuestMem;
    use crate::vmm_virtio::pci::{self as vpci, InjectDecision, VirtioPciError};
    use crate::vmm_virtio::queue::{self as vq, ValidatedDesc};
    use crate::vmm_virtio::rng::{
        self as vr, RngBackend, RngDeviceCfg, RngError, VirtioRng, Q_REQ, RNG_PCI_ID,
    };

    const RNG_RS: &str = "vmm_smoke/src/virtio/rng.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const MOD_RS: &str = "vmm_smoke/src/virtio/mod.rs";
    const PCI_RS: &str = "vmm_smoke/src/virtio/pci.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const ADR: &str = "docs/adr/W13_VIRTIO_RNG.md";
    const LANE_DOC: &str = "docs/tracku/W13_VIRTIO_RNG.md";
    const LANE_PIN: &str = "kernel/tests/r01a-host/src/r_w13_virtio_rng.rs";
    const SIDECAR_LANE: &str = "kernel/logs/solo-integration/w13-virtio-rng.cmd.txt";
    const SIDECAR_REV: &str = "kernel/logs/solo-integration/rev-w13-virtio-rng.cmd.txt";
    const KLOG: &str = "kernel/logs/w13-virtio-rng/carrier-release.host-smp1-m512.log";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W13_VIRTIO_RNG.md";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// Buffer GPAs for posted chains.
    const BUF0: u64 = 0x4_0000;
    const BUF1: u64 = 0x4_2000;

    fn scratch() -> [Option<ValidatedDesc>; 24] {
        [None; 24]
    }

    /// Fixed-pattern backend: `fill` writes `byte` over the whole
    /// span and counts calls (an in-memory PRNG's shape).
    struct PatternRng {
        byte: u8,
        fills: usize,
    }

    impl RngBackend for PatternRng {
        fn fill(&mut self, dst: &mut [u8]) -> usize {
            for b in dst.iter_mut() {
                *b = self.byte;
            }
            self.fills += 1;
            dst.len()
        }
    }

    fn rdev() -> VirtioRng<'static> {
        let cfg = Box::leak(Box::new(RngDeviceCfg::new()));
        VirtioRng::new(cfg, QMAX, RAM_LEN as u64)
    }

    fn program_bars(c: &mut VirtioRng<'static>) {
        c.cfg_write(vpci::CFG_BAR0 as u16, 4, u32::from(IO_BASE))
            .unwrap();
        c.cfg_write(vpci::CFG_BAR0 as u16 + 4, 4, NOTIFY_BASE as u32)
            .unwrap();
        c.cfg_write(vpci::CFG_BAR0 as u16 + 8, 4, (NOTIFY_BASE >> 32) as u32)
            .unwrap();
        c.cfg_write(vpci::CFG_BAR0 as u16 + 12, 4, MSIX_BASE as u32)
            .unwrap();
        c.cfg_write(
            vpci::CFG_COMMAND as u16,
            2,
            // Re-aim (orch4-triage): 30062b651 (fix-w25-virtio-dev F-VD-4) gates MSI-X
            // delivery on BUS_MASTER; the fixture must enable it like a real driver.
            u32::from(vpci::PCI_COMMAND_IO | vpci::PCI_COMMAND_MEM | vpci::PCI_COMMAND_BUS_MASTER),
        )
        .unwrap();
    }

    fn iow(c: &mut VirtioRng<'static>, reg: u16, size: u8, v: u32) -> Result<(), VirtioPciError> {
        c.io_write(IO_BASE + reg, size, v)
    }

    fn ior(c: &mut VirtioRng<'static>, reg: u16, size: u8) -> u32 {
        c.io_read(IO_BASE + reg, size).unwrap()
    }

    fn wr_status(c: &mut VirtioRng<'static>, v: u8) -> Result<(), VirtioPciError> {
        iow(c, vpci::REG_DEVICE_STATUS as u16, 1, u32::from(v))
    }

    fn negotiate(c: &mut VirtioRng<'static>) {
        wr_status(c, vpci::STATUS_ACKNOWLEDGE).unwrap();
        wr_status(c, vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER).unwrap();
        iow(c, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 0).unwrap();
        iow(
            c,
            vpci::REG_DRIVER_FEATURE as u16,
            4,
            (vpci::VIRTIO_F_INDIRECT_DESC | vpci::VIRTIO_F_EVENT_IDX) as u32,
        )
        .unwrap();
        iow(c, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 1).unwrap();
        iow(
            c,
            vpci::REG_DRIVER_FEATURE as u16,
            4,
            (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
        )
        .unwrap();
        wr_status(
            c,
            vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER | vpci::STATUS_FEATURES_OK,
        )
        .unwrap();
        wr_status(
            c,
            vpci::STATUS_ACKNOWLEDGE
                | vpci::STATUS_DRIVER
                | vpci::STATUS_FEATURES_OK
                | vpci::STATUS_DRIVER_OK,
        )
        .unwrap();
    }

    fn program_queue(c: &mut VirtioRng<'static>, qid: u16, size: u16, msix: u16, g: Geom) {
        iow(c, vpci::REG_QUEUE_SELECT as u16, 2, u32::from(qid)).unwrap();
        iow(c, vpci::REG_QUEUE_MSIX_VECTOR as u16, 2, u32::from(msix)).unwrap();
        iow(c, vpci::REG_QUEUE_SIZE as u16, 2, u32::from(size)).unwrap();
        iow(c, vpci::REG_QUEUE_DESC as u16, 4, g.desc as u32).unwrap();
        iow(c, vpci::REG_QUEUE_DESC as u16 + 4, 4, (g.desc >> 32) as u32).unwrap();
        iow(c, vpci::REG_QUEUE_AVAIL as u16, 4, g.avail as u32).unwrap();
        iow(
            c,
            vpci::REG_QUEUE_AVAIL as u16 + 4,
            4,
            (g.avail >> 32) as u32,
        )
        .unwrap();
        iow(c, vpci::REG_QUEUE_USED as u16, 4, g.used as u32).unwrap();
        iow(c, vpci::REG_QUEUE_USED as u16 + 4, 4, (g.used >> 32) as u32).unwrap();
    }

    fn enable_queue(c: &mut VirtioRng<'static>, qid: u16, size: u16, g: Geom) {
        program_queue(c, qid, size, vpci::MSIX_VECTOR_NONE, g);
        iow(c, vpci::REG_QUEUE_ENABLE as u16, 2, 1).unwrap();
    }

    fn armed_rng() -> (VirtioRng<'static>, GuestMem<'static>, PatternRng) {
        let mut c = rdev();
        let m = ram();
        program_bars(&mut c);
        negotiate(&mut c);
        enable_queue(&mut c, Q_REQ, QMAX, G0);
        (
            c,
            m,
            PatternRng {
                byte: 0x5A,
                fills: 0,
            },
        )
    }

    fn bell(
        c: &mut VirtioRng<'static>,
        m: &mut GuestMem<'static>,
        b: &mut impl RngBackend,
        sc: &mut [Option<ValidatedDesc>],
    ) -> Result<vr::RngStep, RngError> {
        let gpa = c.transport().queue_notify_gpa(Q_REQ);
        c.doorbell(m, gpa, b, sc)
    }

    fn post_req(m: &mut GuestMem<'static>, g: Geom, slot: u16, idx: u16, bufs: &[(u64, u32)]) {
        for (i, &(addr, len)) in bufs.iter().enumerate() {
            let d = i as u16;
            let last = i + 1 == bufs.len();
            put_gdesc(
                m,
                g,
                d,
                addr,
                len,
                if last {
                    vq::VIRTQ_DESC_F_WRITE
                } else {
                    vq::VIRTQ_DESC_F_NEXT | vq::VIRTQ_DESC_F_WRITE
                },
                d + 1,
            );
        }
        post_avail(m, g, slot, 0, idx);
    }

    fn used_first(m: &GuestMem<'static>, g: Geom) -> (u32, u32, u16) {
        let id = m.read_obj_unaligned::<u32>(g.used + 4).unwrap();
        let len = m.read_obj_unaligned::<u32>(g.used + 8).unwrap();
        let idx = m.read_obj_unaligned::<u16>(g.used + 2).unwrap();
        (id, len, idx)
    }

    // === merge + surface ===

    /// Lane anchors exist at this head; no committed merge markers
    /// in any lane file; the review doc + own sidecar are present
    /// (zero kernel/src + shared/ bytes in the lane's own commit -
    /// verified by `git diff` in the sidecar).
    #[test]
    fn merge_surface_and_anchors() {
        for rel in [
            RNG_RS,
            LEG_RS,
            MOD_RS,
            PCI_RS,
            ADR,
            LANE_DOC,
            LANE_PIN,
            SIDECAR_LANE,
            REVIEW_DOC,
        ] {
            let src = read_anchor(rel);
            for line in src.lines() {
                assert!(
                    !line.starts_with("<<<<<<<")
                        && !line.starts_with(">>>>>>>")
                        && !line.starts_with("|||||||"),
                    "{rel} carries a merge marker"
                );
            }
        }
        assert!(anchor_path(KLOG).exists(), "carrier log absent");
        assert!(anchor_path(SIDECAR_REV).exists(), "review sidecar absent");
        let module = read_anchor(MOD_RS);
        assert!(module.contains("pub mod rng;"), "rng not mounted");
        // The lane pin file carries 17 #[test]s (the TRACK-U row's
        // "16 tests" cell is F-W13VR-REV-2).
        let pins = read_anchor(LANE_PIN);
        let n_tests = pins.matches("#[test]").count();
        assert_eq!(n_tests, 17, "lane pin count drifted: {n_tests}");
        // The drives are real: the lane pin calls the model's own
        // entry points, not fixture shims.
        for needle in [
            "cfg_read",
            "io_write",
            "doorbell",
            "post_avail",
            "put_gdesc",
        ] {
            assert!(
                pins.matches(needle).count() >= 2,
                "lane pin drive surface thinned: {needle}"
            );
        }
    }

    // === PCI config + devcfg honesty (fresh drive) ===

    /// Re-derived identity: 0x1AF4/0x1044, rev 1, class FF/00/00,
    /// subsystem 0x0044 (the spec's ">= 0x40" convention, the QEMU
    /// shape), one queue, DEVICE_CFG length 0 with defined-zero
    /// reads - spec 5.5.1 verbatim.
    #[test]
    fn pci_config_and_devcfg_rederived() {
        let mut c = rdev();
        program_bars(&mut c);
        assert_eq!(
            c.cfg_read(vpci::CFG_VENDOR as u16, 4).unwrap(),
            u32::from(RNG_PCI_ID) << 16 | u32::from(vpci::PCI_VENDOR_VIRTIO)
        );
        assert_eq!(c.cfg_read(vpci::CFG_REVISION as u16, 1).unwrap(), 1);
        assert_eq!(c.cfg_read(vpci::CFG_CLASS as u16 + 2, 1).unwrap(), 0xFF);
        assert_eq!(
            c.cfg_read(vpci::CFG_SUBSYS_ID as u16, 2).unwrap(),
            0x0040 + u32::from(vr::VIRTIO_DEV_RNG)
        );
        assert_eq!(ior(&mut c, vpci::REG_NUM_QUEUES as u16, 2), 1);
        // 5.5.1: no device cfg - cap length 0, reads defined zeros,
        // writes the transport no-op.
        assert_eq!(c.cfg_read(vpci::CAP_DEVICE_OFF as u16 + 12, 4).unwrap(), 0);
        let d = vpci::DEVCFG_OFF as u16;
        assert_eq!(ior(&mut c, d, 4), 0);
        c.io_write(IO_BASE + d, 4, 0xFFFF_FFFF).unwrap();
        assert_eq!(ior(&mut c, d, 4), 0);
        assert!(!c.transport().needs_reset());
    }

    // === virtqueue semantics (fresh drives, review's own vectors) ===

    /// One writable chain fills byte-for-byte; used ring posts
    /// {head, filled} and idx advances. A second chain re-derives
    /// idx monotonicity (2 after two completions).
    #[test]
    fn requestq_fill_and_used_ring_rederived() {
        let (mut c, mut m, mut b) = armed_rng();
        let mut sc = scratch();
        post_req(&mut m, G0, 0, 1, &[(BUF0, 96)]);
        let step = bell(&mut c, &mut m, &mut b, &mut sc).unwrap();
        let ch = step.chain.expect("chain must be served");
        assert_eq!((ch.head, ch.descs, ch.qid, ch.bytes), (0, 1, Q_REQ, 96));
        let mut got = [0u8; 96];
        m.copy_out(BUF0, &mut got).unwrap();
        assert_eq!(got, [0x5A; 96]);
        assert_eq!(used_first(&m, G0), (0, 96, 1));

        post_req(&mut m, G0, 1, 2, &[(BUF1, 48)]);
        bell(&mut c, &mut m, &mut b, &mut sc).unwrap();
        assert_eq!(used_first(&m, G0).2, 2, "used idx monotonic");
        assert!(!c.transport().needs_reset());
    }

    /// The device-writable gate: a readable desc on the requestq is
    /// a routed `DescNotWritable` + NEEDS_RESET and the guest span
    /// keeps its bytes; a dangling NEXT is `Transport(Queue)` +
    /// NEEDS_RESET - counted, never a crash.
    #[test]
    fn writable_gate_and_malformed_rederived() {
        let (mut c, mut m, mut b) = armed_rng();
        let mut sc = scratch();
        // Readable head desc (no WRITE flag) - violation.
        put_gdesc(&mut m, G0, 0, BUF0, 64, 0, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let e = bell(&mut c, &mut m, &mut b, &mut sc).unwrap_err();
        assert_eq!(e, RngError::DescNotWritable { index: 0 });
        assert!(c.transport().needs_reset());
        let mut got = [0u8; 64];
        m.copy_out(BUF0, &mut got).unwrap();
        assert_eq!(got, [0u8; 64], "no byte may move before the gate");

        // Dangling NEXT chain on a fresh device - engine error.
        let (mut c2, mut m2, mut b2) = armed_rng();
        let mut sc2 = scratch();
        put_gdesc(
            &mut m2,
            G0,
            0,
            BUF0,
            64,
            vq::VIRTQ_DESC_F_NEXT | vq::VIRTQ_DESC_F_WRITE,
            400,
        );
        post_avail(&mut m2, G0, 0, 0, 1);
        let e2 = bell(&mut c2, &mut m2, &mut b2, &mut sc2).unwrap_err();
        match e2 {
            RngError::Transport(VirtioPciError::Queue(_)) => {}
            other => panic!("expected Queue error, got {other:?}"),
        }
        assert!(c2.transport().needs_reset());
    }

    /// Queue-empty idles: no avail movement -> no chain, no used
    /// write. Reset clears queues: NEEDS_RESET -> status-0 ->
    /// renegotiate -> the queue serves a fresh chain.
    #[test]
    fn empty_idle_and_reset_recovery_rederived() {
        let (mut c, mut m, mut b) = armed_rng();
        let mut sc = scratch();
        let step = bell(&mut c, &mut m, &mut b, &mut sc).unwrap();
        assert!(step.chain.is_none(), "queue-empty must idle");
        assert_eq!(b.fills, 0);

        // Violate, reset, re-negotiate, re-enable, serve.
        put_gdesc(&mut m, G0, 0, BUF0, 64, 0, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        assert!(bell(&mut c, &mut m, &mut b, &mut sc).is_err());
        assert!(c.transport().needs_reset());
        wr_status(&mut c, 0).unwrap();
        assert_eq!(ior(&mut c, vpci::REG_DEVICE_STATUS as u16, 1), 0);
        negotiate(&mut c);
        enable_queue(&mut c, Q_REQ, QMAX, G0);
        post_req(&mut m, G0, 0, 1, &[(BUF0, 32)]);
        let step = bell(&mut c, &mut m, &mut b, &mut sc).unwrap();
        assert_eq!(step.chain.unwrap().bytes, 32);
        assert!(!c.transport().needs_reset());
    }

    /// Indirect chain: the ring's one desc is the INDIRECT shell,
    /// the writable descs live in the table; the shell itself is
    /// excluded from the fill (the shared construction's shape).
    #[test]
    fn indirect_chain_rederived() {
        const ITAB: u64 = 0x5_0000;
        let (mut c, mut m, mut b) = armed_rng();
        let mut sc = scratch();
        put_desc(
            &mut m,
            ITAB,
            0,
            BUF0,
            64,
            vq::VIRTQ_DESC_F_WRITE | vq::VIRTQ_DESC_F_NEXT,
            1,
        );
        put_desc(&mut m, ITAB, 1, BUF1, 32, vq::VIRTQ_DESC_F_WRITE, 0);
        put_gdesc(&mut m, G0, 0, ITAB, 32, vq::VIRTQ_DESC_F_INDIRECT, 0);
        post_avail(&mut m, G0, 0, 0, 1);
        let step = bell(&mut c, &mut m, &mut b, &mut sc).unwrap();
        let ch = step.chain.unwrap();
        // descs counts the avail chain (shell + 2 table entries);
        // bytes counts only the filled write surface.
        assert_eq!(
            (ch.descs, ch.bytes),
            (3, 96),
            "shell + table descs, table bytes"
        );
        let mut got = [0u8; 32];
        m.copy_out(BUF1, &mut got).unwrap();
        assert_eq!(got, [0x5A; 32]);
        assert!(!c.transport().needs_reset());
    }

    // === entropy source (verbatim, exclusive) ===

    /// `W13Entropy` is xorshift64* exactly: the shift triple 12/25/27,
    /// Vigna's star multiplier `0x2545_F491_4F6C_DD1D`, the named seed
    /// `0x5713_5EED_D11C_E47E`, always-full `fill` with fill/byte
    /// census; no urandom/getentropy/rand path exists in vmm_smoke.
    #[test]
    fn entropy_source_verbatim_rederived() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W13_RNG_SEED: u64 = 0x5713_5EED_D11C_E47E",
            "x ^= x >> 12",
            "x ^= x << 25",
            "x ^= x >> 27",
            "x.wrapping_mul(0x2545_F491_4F6C_DD1D)",
            "W13Entropy",
            "self.fills += 1",
            "self.bytes += dst.len()",
        ] {
            assert!(leg.contains(needle), "entropy source drifted: {needle}");
        }
        // No host-entropy door: no urandom/getentropy/rand-read path
        // anywhere in the vehicle crate's sources.
        for rel in [LEG_RS, RNG_RS] {
            let src = read_anchor(rel);
            for bad in [
                "urandom",
                "getentropy",
                "/dev/random",
                "rand::",
                "thread_rng",
            ] {
                assert!(
                    !src.contains(bad),
                    "{rel} carries a host-entropy door: {bad}"
                );
            }
        }
        // Every doc surface names NON-CRYPTOGRAPHIC verbatim.
        for rel in [ADR, LANE_DOC, SIDECAR_LANE] {
            assert!(
                read_anchor(rel).contains("NON-CRYPTOGRAPHIC"),
                "{rel} dropped the NON-CRYPTOGRAPHIC naming"
            );
        }
    }

    // === interrupt path: one merged door ===

    /// MSI-X armed -> `Inject{addr,data}` (same InjectDecision the
    /// blk/net drains take); the leg's rng arm calls the same
    /// `vm_inject_interrupt` door as blk/net - no second path; INTx
    /// unwired per bound (PIN 0 / LINE 0xFF in the cfg image).
    #[test]
    fn inject_door_and_intx_rederived() {
        // Drive: armed MSI-X -> Inject decision on completion.
        let mut c = rdev();
        let mut m = ram();
        let mut b = PatternRng {
            byte: 0x33,
            fills: 0,
        };
        program_bars(&mut c);
        wr_status(&mut c, vpci::STATUS_ACKNOWLEDGE).unwrap();
        wr_status(&mut c, vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER).unwrap();
        iow(&mut c, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 0).unwrap();
        iow(
            &mut c,
            vpci::REG_DRIVER_FEATURE as u16,
            4,
            vpci::VIRTIO_F_INDIRECT_DESC as u32,
        )
        .unwrap();
        iow(&mut c, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 1).unwrap();
        iow(
            &mut c,
            vpci::REG_DRIVER_FEATURE as u16,
            4,
            (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
        )
        .unwrap();
        wr_status(
            &mut c,
            vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER | vpci::STATUS_FEATURES_OK,
        )
        .unwrap();
        wr_status(
            &mut c,
            vpci::STATUS_ACKNOWLEDGE
                | vpci::STATUS_DRIVER
                | vpci::STATUS_FEATURES_OK
                | vpci::STATUS_DRIVER_OK,
        )
        .unwrap();
        program_queue(&mut c, Q_REQ, QMAX, 1, G0);
        iow(&mut c, vpci::REG_QUEUE_ENABLE as u16, 2, 1).unwrap();
        put_msix_entry(&mut m, MSIX_BASE, 1, 0xFEE0_0000, 0x42, 0);
        c.cfg_write(vpci::CAP_MSIX_OFF as u16 + 2, 2, 0x8000)
            .unwrap();
        let mut sc = scratch();
        post_req(&mut m, G0, 0, 1, &[(BUF0, 32)]);
        let step = bell(&mut c, &mut m, &mut b, &mut sc).unwrap();
        assert_eq!(
            step.irq,
            Some(InjectDecision::Inject {
                addr: 0xFEE0_0000,
                data: 0x42
            })
        );

        // The leg's rng drain is the SAME door call as blk/net.
        let leg = read_anchor(LEG_RS);
        let i = leg.find("fn w13_service").expect("w13_service");
        let window = &leg[i..i + 2600];
        assert!(
            window.contains("w14_deliver"), /* Re-aim (sweep-w16-census): rng drain rides the merged w14_deliver door */
            "rng drain must ride the merged Inject door"
        );
        // INTx unwired per bound: the transport's cfg image carries
        // PIN 0 / LINE 0xFF, and no leg line asserts an INTx route.
        let pci = read_anchor(PCI_RS);
        let f = flat(&pci);
        assert!(
            f.contains("CFG_IRQ_LINE") && f.contains("0xFF"),
            "IRQ_LINE must read 0xFF (unconnected)"
        );
    }

    // === the PCI tail: evidence pins (the finding is the docs) ===

    /// The committed carrier log itself proves the guest DID
    /// enumerate-and-fail: calibration skipped, `pci_direct_probe`
    /// ran (the CF8/data-port scan), `Fatal: No config space access
    /// function found`, `System does not support PCI`, then the
    /// guest boots on to the OOM park. `w11_cfg_decode` maps only
    /// devs 2/3/4 - no dev-0 host-bridge arm exists.
    #[test]
    fn pci_tail_evidence_rederived() {
        let log = read_anchor(KLOG);
        let lines: Vec<&str> = log.lines().collect();
        assert_eq!(lines.len(), 206_195, "carrier log length drifted");
        for needle in [
            "Calibrating delay loop (skipped)",
            "PCI: Fatal: No config space access function found",
            "PCI: Using host bridge windows from ACPI",
            "PCI: System does not support PCI",
            "[vmm_smoke] w13 virtio-rng present: pci 00:04.0 id 0x1044",
            "[vmm_smoke] w11 virtio-blk present: pci 00:02.0 id 0x1042",
            "[vmm_smoke] w12 virtio-net present: pci 00:03.0 id 0x1041",
            "w9 timer park census",
        ] {
            assert!(log.contains(needle), "carrier missing {needle}");
        }
        // Ordering: calibration skipped BEFORE the PCI failure, the
        // PCI tail BEFORE the OOM panic, and no guest lines after it.
        let pos = |n: &str| log.find(n).expect("needle");
        assert!(pos("Calibrating delay loop (skipped)") < pos("PCI: Fatal"));
        assert!(pos("PCI: System does not support PCI") < pos("Kernel panic"));
        let panic = pos("---[ end Kernel panic");
        let tail = &log[panic..];
        assert!(
            !tail.contains("[guest]") || tail.matches("[guest]").count() <= 1,
            "guest lines after the panic end marker"
        );
        // The decode's dead-bus shape: devs 2/3/4 -> slots 0/1/2,
        // everything else usize::MAX.
        let leg = read_anchor(LEG_RS);
        let i = leg.find("fn w11_cfg_decode").expect("decode fn");
        let window = &leg[i..i + 1400];
        for arm in [
            "PciFunc::VirtioBlk",
            "PciFunc::VirtioNet",
            "PciFunc::VirtioRng",
        ]
        /* Re-aim (sweep-w16-census): decode arms are PciFunc variants in the fused tree */
        {
            assert!(window.contains(arm), "decode missing {arm}");
        }
        let f = flat(window);
        assert!(
            !f.contains("dev==0") && !f.contains("dev==W13_HOST") && !window.contains("dev == 0"),
            "a dev-0 host-bridge arm is the model fix this review's F-1 pins"
        );
    }

    // === census + literals ===

    /// Ledger literals at this head: TRACK-U `| ` rows (the lane
    /// pin's 576 + this review's END row), the stage_span band (the
    /// re-measured union demand 83: 78 PT_LOAD + 4 stack + DDENV -
    /// rebuilt at this head with the carrier's own agent.ld recipe),
    /// and the re-derived `init/src/loader.rs` census cell.
    #[test]
    fn census_literals_rederived() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|l| l.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 577 -> 625 (+1 sweep END row) */
            "TRACK-U row census at this head"
         /* heal (w25-heal-derived, r_rev_w13_virtio_rng::census_literals_rederived): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        let loader = read_anchor(LOADER_RS);
        assert!(
            flat(&loader).contains("stage_span:SlotSpan{base:3888,limit:3989," /* Re-aim (sweep-w16-census): union band -> 3989; // comment after the comma -- no brace */),
            "union demand-83 stage_span"
        );
        assert_eq!(
            crate::expected_count("init/src/loader.rs"),
            4_949, /* Re-aim (sweep-w16-census): loader census cell -> 4_949 */
            "loader census cell at this head"
        );
        // The lane's six sibling band pins carry the fused 3971
        // literal (re-aimed - verified, not drifted).
        for f in [
            "kernel/tests/r01a-host/src/r26_2.rs",
            "kernel/tests/r01a-host/src/r26_8.rs",
            "kernel/tests/r01a-host/src/r29_5.rs",
            "kernel/tests/r01a-host/src/r36_2.rs",
            "kernel/tests/r01a-host/src/r41_ev.rs",
            "kernel/tests/r01a-host/src/r_w12_pit_rtc_rev1.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("limit:3989") || s.contains("limit: 3989"), /* Re-aim (sweep-w16-census): fused band -> 3989 */
                "{f} stage_span literal not at the fused band"
            );
        }
    }

    // === review bookkeeping ===

    /// This lane's own anchors: the review doc lists all three
    /// findings; TRACK-U's last row is `| w13-virtio-rng-rev |`;
    /// lib.rs END carries `pub mod r_rev_w13_virtio_rng;` and the
    /// sorted MODS/ROWS admits; the sidecar exists.
    #[test]
    fn review_bookkeeping() {
        let doc = read_anchor(REVIEW_DOC);
        for n in 1..=3 {
            assert!(
                doc.contains(&format!("F-W13VR-REV-{n}")),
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
            last_row.starts_with("| w13-virtio-rng-rev |") || successor_admits(last_row),
            "the review row must be the ledger's last: {last_row}"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("pub mod decls");
        assert!(
            last_mod.starts_with("pub mod r_rev_w13_virtio_rng;") || successor_admits(last_mod),
            "the review decl must be the last: {last_mod}"
        );
        assert!(lib.contains("\"r_rev_w13_virtio_rng\""), "MODS admit");
        assert!(lib.contains("\"| w13-virtio-rng-rev |\""), "ROWS admit");
        assert!(anchor_path(SIDECAR_REV).exists());
    }

    // === expected-red defect pins (assert the CORRECT state) ===

    /// F-W13VR-REV-1 (M): the guest DID run PCI enumeration and it
    /// permanently fails - `pci_sanity_check` finds no HOST_BRIDGE/
    /// VGA/Intel/Compaq on bus 0 because `w11_cfg_decode` decodes
    /// 00:00.0 to the dead-bus default. The doc's "parks before
    /// enumerating" narrative and the sidecar's "answers cfg cycles
    /// VMM-side only" diagnosis both mis-describe the bound.
    /// Correct state: a dev-0 host-bridge arm in the decode, or the
    /// bound named verbatim in the lane doc AND sidecar.
    #[test]
    fn defect_m_w13vr_rev1_host_bridge_bound_unnamed() {
        let leg = read_anchor(LEG_RS);
        let i = leg.find("fn w11_cfg_decode").expect("decode fn");
        let window = &leg[i..i + 1400];
        // Model fix path: a dev-0 arm appears in the decode.
        let modeled = window.contains("dev == 0") || flat(window).contains("dev==0");
        // Doc fix path: the bound is named in both surfaces.
        let names_bound = |src: &str| {
            src.contains("host bridge")
                && (src.contains("00:00.0")
                    || src.contains("sanity")
                    || src.contains("HOST_BRIDGE"))
        };
        let named = names_bound(&read_anchor(LANE_DOC)) && names_bound(&read_anchor(SIDECAR_LANE));
        assert!(
            modeled || named,
            "F-W13VR-REV-1: the guest's pci_sanity_check fails on the \
             unmodeled 00:00.0 host bridge - name the bound or model it"
        );
    }

    /// F-W13VR-REV-2 (n): the lane's TRACK-U row claims "16 tests";
    /// the pin file carries 17 `#[test]`s. Correct state: the
    /// census cell says 17.
    #[test]
    fn defect_n_w13vr_rev2_tracku_pin_count() {
        let ledger = read_anchor(TRACKER);
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| w13-virtio-rng |"))
            .expect("lane row");
        assert!(
            row.contains("17 tests"),
            "F-W13VR-REV-2: the row's pin-count cell must match the file (17)"
        );
    }

    /// F-W13VR-REV-3 (n): the lane's 4_860 -> 4_865 loader re-aim
    /// orphaned `r_corr_w13_uart16550_rx::corr_rev3_orphaned_w4_cell_named`
    /// (asserts the 4_860 census literal - red at this tip), and
    /// SIBLING DRIFT names only the `r_rev` twin. Correct state:
    /// the sidecar names the corr twin's orphan.
    #[test]
    fn defect_n_w13vr_rev3_orphaned_corr_loader_cell() {
        let corr = read_anchor("kernel/tests/r01a-host/src/r_corr_w13_uart16550_rx.rs");
        assert!(
            corr.contains("expected_count(\"init/src/loader.rs\")"),
            "the sibling pin's census cell must exist to bind this finding"
        );
        let sidecar = read_anchor(SIDECAR_LANE);
        assert!(
            sidecar.contains("r_corr_w13_uart16550_rx"),
            "F-W13VR-REV-3: SIBLING DRIFT must name the orphaned corr twin"
        );
    }
}
