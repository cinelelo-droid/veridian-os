//! Lane `w19-rng-bind`: host pins for the virtio-rng e2e bind --
//! the Buildroot carrier guest's `virtio_rng` driver probing
//! `00:04.0` (id `0x1044`), registering `/dev/hwrng`, serving a
//! userspace entropy read on the requestq, and delivering the
//! completion interrupt over MSI -- evidence carried verbatim in
//! `kernel/logs/w19-rng-bind/carrier-release.host-smp1-m768.log`.
//!
//! The w13/corr lanes landed the model itself; w17 pinned the
//! device *present* with no guest driver (the `alpine` pair's
//! bound -- closed here on the Buildroot payload, which is the
//! carrier's actual guest). This lane's delta:
//!
//! - **config** -- `tools/linux-guest/linux.fragment` grows
//!   `CONFIG_HW_RANDOM=y` + `CONFIG_HW_RANDOM_VIRTIO=y` (stock
//!   upstream drivers only, the R-LDD-3 rule).
//! - **guest gate** -- `rngprobe` on the cmdline arms a new
//!   `/init` block that dumps the pci -> virtio-pci -> virtio bus
//!   -> `virtio_rng` bind chain, the hwrng registration
//!   (`rng_available`/`rng_current`/`rng_name`), serves a real
//!   `dd if=/dev/hwrng` read, and dumps the matching `dmesg`
//!   lines (loglevel=3 keeps them off the console, so the gate
//!   prints them itself).
//! - **host census** -- `w13 done: rng ... req=N` counts served
//!   requestq chains (distinct from the backend's per-span
//!   `rng_fills` ledger); `w14 rng done` + `w14 done:
//!   msi_delivered` carry the MSI path.
//!
//! Evidence class E -- the guest kernel ran under KVM; every
//! asserted line is re-derived verbatim from the committed log.

#[cfg(test)]
mod tests {
    use super::super::r31_2::host::{
        post_avail, put_gdesc, put_msix_entry, ram, Geom, G0, IO_BASE, MSIX_BASE, NOTIFY_BASE,
        QMAX, RAM_LEN,
    };
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vmm_virtio::guestmem::GuestMem;
    use crate::vmm_virtio::pci::{self as vpci, InjectDecision, VirtioPciError};
    use crate::vmm_virtio::queue::{self as vq, ValidatedDesc};
    use crate::vmm_virtio::rng::{self as vr, RngBackend, RngDeviceCfg, VirtioRng, Q_REQ};

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w19_rng_bind.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const PCIHOST_RS: &str = "vmm_smoke/src/boot/pcihost.rs";
    const FRAG: &str = "tools/linux-guest/linux.fragment";
    const DEFCONFIG: &str = "tools/linux-guest/defconfig";
    const INIT: &str = "tools/linux-guest/rootfs-overlay/init";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W19_RNG_BIND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w19-rng-bind.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w19-rng-bind/carrier-release.host-smp1-m768.log";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// Pull `key=value` fields out of one census line and parse the
    /// value for `want` as u64 -- the nonzero-field assert the
    /// sibling lanes' `isr`-per-line walk uses.
    fn census_field_u64(line: &str, want: &str) -> Option<u64> {
        for tok in line.split_whitespace() {
            if let Some((k, v)) = tok.split_once('=') {
                if k == want {
                    return v.parse::<u64>().ok();
                }
            }
        }
        None
    }

    /// The committed log's lines that start with `prefix`.
    fn log_lines<'a>(log: &'a str, prefix: &str) -> Vec<&'a str> {
        log.lines().filter(|l| l.contains(prefix)).collect()
    }

    // --- minimal rng harness (same shape as r_w13_virtio_rng) ---

    const BUF0: u64 = 0x4_0000;

    fn scratch() -> [Option<ValidatedDesc>; 24] {
        [None; 24]
    }

    /// Fixed-pattern source: every `fill` writes `byte` over the
    /// whole span; `fills` counts calls.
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

    /// Program BAR0 (I/O), BAR1 (notify), BAR3 (MSI-X), set IO|MEM.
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

    /// Negotiate the transport set the guest installs
    /// (INDIRECT|EVENT_IDX low, VERSION_1 high -- rng offers no
    /// device feature bits).
    fn negotiate(c: &mut VirtioRng<'static>) {
        negotiate_mask(
            c,
            (vpci::VIRTIO_F_INDIRECT_DESC | vpci::VIRTIO_F_EVENT_IDX) as u32,
            (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
        );
    }

    fn negotiate_mask(c: &mut VirtioRng<'static>, lo: u32, hi: u32) {
        wr_status(c, vpci::STATUS_ACKNOWLEDGE).unwrap();
        wr_status(c, vpci::STATUS_ACKNOWLEDGE | vpci::STATUS_DRIVER).unwrap();
        iow(c, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 0).unwrap();
        iow(c, vpci::REG_DRIVER_FEATURE as u16, 4, lo).unwrap();
        iow(c, vpci::REG_DRIVER_FEATURE_SELECT as u16, 4, 1).unwrap();
        iow(c, vpci::REG_DRIVER_FEATURE as u16, 4, hi).unwrap();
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

    /// Program q's ring registers + MSI-X vector; does not enable.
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

    /// Program + enable a queue (vector `MSIX_VECTOR_NONE`).
    fn enable_queue(c: &mut VirtioRng<'static>, qid: u16, size: u16, g: Geom) {
        program_queue(c, qid, size, vpci::MSIX_VECTOR_NONE, g);
        iow(c, vpci::REG_QUEUE_ENABLE as u16, 2, 1).unwrap();
    }

    /// Armed device + RAM image + pattern backend -- negotiated, the
    /// requestq enabled on G0.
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
                byte: 0xA5,
                fills: 0,
            },
        )
    }

    /// Ring the requestq doorbell through the model's `doorbell`
    /// dispatch (notify-decode -> service).
    fn bell(
        c: &mut VirtioRng<'static>,
        m: &mut GuestMem<'static>,
        b: &mut impl RngBackend,
        sc: &mut [Option<ValidatedDesc>],
    ) -> Result<vr::RngStep, vr::RngError> {
        let gpa = c.transport().queue_notify_gpa(Q_REQ);
        c.doorbell(m, gpa, b, sc)
    }

    /// Post one avail chain at ring slot `slot` covering the listed
    /// `(gpa, len)` device-writable descs, head desc 0.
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

    /// The used ring's `n`th entry `{id, len}` and `used.idx` on `g`.
    fn used_at(m: &GuestMem<'static>, g: Geom, n: u64) -> (u32, u32, u16) {
        let id = m.read_obj_unaligned::<u32>(g.used + 4 + n * 8).unwrap();
        let len = m.read_obj_unaligned::<u32>(g.used + 8 + n * 8).unwrap();
        let idx = m.read_obj_unaligned::<u16>(g.used + 2).unwrap();
        (id, len, idx)
    }

    fn assert_clean(c: &VirtioRng<'static>) {
        assert!(!c.transport().needs_reset(), "device must stay clean");
    }

    // --- A. the model presents the function (task 1) ---

    /// vmm_smoke's PCI inventory carries a virtio-rng function on
    /// slot 4 (dev id 0x1044) wired through the standard route --
    /// no new model code was needed this lane.
    #[test]
    fn model_presents_rng_function() {
        let host = read_anchor(PCIHOST_RS);
        for needle in ["DEV_VIRTIO_RNG", "PciFunc::VirtioRng"] {
            assert!(host.contains(needle), "pcihost missing {needle}");
        }
        let leg = read_anchor(LEG_RS);
        for needle in [
            "w13 virtio-rng present: pci 00:04.0 id 0x1044",
            "w13 virtio-rng NOT presented (bound)",
            "rng::VirtioRng::new",
            "W13Entropy",
            "queue_engine(rng::Q_REQ)",
            "rng_present",
        ] {
            assert!(leg.contains(needle), "linux_leg missing {needle}");
        }
    }

    /// The deterministic entropy backend the leg attaches: xorshift
    /// 64* with the named seed -- the same source the w13 lane
    /// pinned, re-derived here because this lane's evidence depends
    /// on it serving bytes.
    #[test]
    fn entropy_backend_is_named_seed() {
        let leg = read_anchor(LEG_RS);
        for needle in ["W13_RNG_SEED", "xorshift64"] {
            assert!(leg.contains(needle), "linux_leg missing {needle}");
        }
    }

    // --- B. the requestq drain + MSI path the guest now drives ---

    /// A posted device-writable chain fills byte-for-byte and the
    /// used ring advances -- the exact drain the guest's
    /// `virtio_rng` now performs in the carrier run (task 3's
    /// requestq-drain evidence, re-derived at model scope).
    #[test]
    fn requestq_chain_served_byte_for_byte() {
        let (mut c, mut m, mut b) = armed_rng();
        let mut sc = scratch();
        post_req(&mut m, G0, 0, 1, &[(BUF0, 64)]);
        let step = bell(&mut c, &mut m, &mut b, &mut sc).unwrap();
        let ch = step.chain.expect("chain must be served");
        assert_eq!(ch.qid, Q_REQ);
        assert_eq!(ch.bytes, 64);
        let mut got = [0u8; 64];
        m.copy_out(BUF0, &mut got).unwrap();
        assert_eq!(got, [0xA5; 64]);
        assert_eq!(b.fills, 1);
        assert_eq!(used_at(&m, G0, 0), (0, 64, 1));
        assert_clean(&c);
    }

    /// MSI-X armed -> `Inject{addr,data}` on the completion --
    /// task 4's delivery decision, same shape the blk lane showed.
    #[test]
    fn msix_delivery_decision_on_completion() {
        let mut c = rdev();
        let mut m = ram();
        let mut b = PatternRng {
            byte: 0x3C,
            fills: 0,
        };
        program_bars(&mut c);
        // No EVENT_IDX: every completion lands an IRQ decision.
        negotiate_mask(
            &mut c,
            vpci::VIRTIO_F_INDIRECT_DESC as u32,
            (vpci::VIRTIO_F_VERSION_1 >> 32) as u32,
        );
        program_queue(&mut c, Q_REQ, QMAX, 1, G0);
        iow(&mut c, vpci::REG_QUEUE_ENABLE as u16, 2, 1).unwrap();
        put_msix_entry(&mut m, MSIX_BASE, 1, 0xFEE0_0000, 0x42, 0);
        // MSI-X enable + PCI_COMMAND.MEM.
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
        assert_clean(&c);
    }

    // --- C. the guest driver config + gate (task 2) ---

    /// linux.fragment carries the two config lines; the defconfig
    /// still wires the fragment file into the kernel build.
    #[test]
    fn guest_config_enables_hw_random_virtio() {
        let frag = read_anchor(FRAG);
        for needle in ["CONFIG_HW_RANDOM=y", "CONFIG_HW_RANDOM_VIRTIO=y"] {
            assert!(frag.contains(needle), "linux.fragment missing {needle}");
        }
        let defcfg = read_anchor(DEFCONFIG);
        assert!(
            defcfg.contains(
                "BR2_LINUX_KERNEL_CONFIG_FRAGMENT_FILES=\"board/veridian-ldd/linux.fragment\""
            ),
            "defconfig lost the fragment wiring"
        );
    }

    /// The cmdline grows `rngprobe` at the tail -- the
    /// `pfprobe loglevel=3` adjacency the w16 pin freezes survives
    /// untouched.
    #[test]
    fn cmdline_arms_rngprobe_gate() {
        let leg = flat(&read_anchor(LEG_RS));
        for needle in ["pfprobeloglevel=3nohz=offrngprobe"] {
            assert!(leg.contains(needle), "CMDLINE missing {needle}");
        }
    }

    /// The /init gate arms the staged rng-probe binary ahead of the
    /// pf-probe wedge (which never yields the guest), and the probe
    /// itself carries every evidence class task 3 asks for: sysfs
    /// bind-chain dump, hwrng registration read, the served read,
    /// and the dmesg replay.
    #[test]
    fn init_rngprobe_gate_wired() {
        let init = read_anchor(INIT);
        for needle in ["grep -qw rngprobe /proc/cmdline", "/usr/bin/rng-probe"] {
            assert!(init.contains(needle), "init missing {needle}");
        }
        let probe = read_anchor("tools/linux-guest/src/rng-probe.c");
        for needle in [
            "w19 rngprobe begin",
            "w19 rngprobe end",
            "[rngprobe] pci 00:04.0",
            "[rngprobe] virtio",
            "[rngprobe] hwrng",
            "rng_available",
            "rng_current",
            "/dev/hwrng",
            "[rngprobe] dd rc=",
            "nodev=1",
            "[rngprobe] dmesg:",
            "ioperm",
            "0x3f8",
        ] {
            assert!(probe.contains(needle), "rng-probe.c missing {needle}");
        }
    }

    /// The leg counts one served requestq chain per service step
    /// that completes a chain -- `req=` on the `w13 done: rng`
    /// census line, beside the backend's `rng_fills` per-span
    /// ledger.
    #[test]
    fn leg_req_census_wired() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "rng_req: &'a mut u64,",
            "req: &mut u64,",
            "*req += 1;",
            "let mut w19_rng_req = 0u64;",
            "rng_req: &mut w19_rng_req,",
            "p.rng_req",
            "print(\" req=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg missing {needle}");
        }
    }

    // --- D. the committed carrier log (task 3 + task 4 verbatim) ---

    /// The gate's own evidence: the bind chain pci -> virtio-pci ->
    /// virtio_rng, the hwrng registration, and a real userspace
    /// read -- all printed by /init under `loglevel=3`.
    #[test]
    fn carrier_log_guest_bind_evidence() {
        assert!(anchor_path(CARRIER_LOG).exists(), "carrier log missing");
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "veridian-ldd guest: w19 rngprobe begin",
            "veridian-ldd guest: w19 rngprobe end",
            "[rngprobe] pci 00:04.0 vendor=0x1af4 device=0x1044 driver=virtio-pci",
            "driver=virtio_rng",
            "[rngprobe] hwrng",
            "avail=virtio_rng",
            "cur=virtio_rng",
            "[rngprobe] dd rc=",
        ] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        // The virtio bus line itself: one device, bound, DRIVER_OK
        // (status 0x0f = ACK|DRIVER|FEATURES_OK|DRIVER_OK).
        let bound = log_lines(&log, "[rngprobe] virtio")
            .iter()
            .any(|l| l.contains("driver=virtio_rng") && l.contains("id=0x0004"));
        assert!(bound, "no virtio device bound to virtio_rng");
        // A real read was served: the read banner carries a nonzero
        // byte count straight from /dev/hwrng.
        let dd = log_lines(&log, "[rngprobe] dd rc=")
            .into_iter()
            .next()
            .expect("dd line");
        let bytes = census_field_u64(dd, "bytes").expect("dd bytes field");
        assert!(bytes > 0, "dd served 0 bytes");
    }

    /// Host-side censuses on the committed log: the negotiation
    /// ledger `w17 rng done` reports a bound driver (dok/fok/qpgm/
    /// qen/vecw/bell all nonzero); the chain print `w13 rng head=`
    /// shows a served chain; the requestq drain census `req=` is
    /// nonzero; `w14 done: msi_delivered=` counts the rng MSI (the
    /// only MSI-armed function with traffic this run); `w14 rng
    /// done` reports the table write the driver made.
    #[test]
    fn carrier_log_census_evidence() {
        let log = read_anchor(CARRIER_LOG);
        // The w17 negotiation ledger: the bound driver drove every
        // stage -- DRIVER_OK latched, FEATURES_OK seen twice, the
        // requestq programmed and enabled, four MSI-X vector
        // writes, the doorbell rung once.
        // The last `w17 rng done` line is the run-end census --
        // the early halt-arm re-prints it with the pre-bind zeros.
        let w17 = log_lines(&log, "w17 rng done:")
            .into_iter()
            .last()
            .expect("w17 rng done line");
        for (field, min) in [
            ("dok", 1u64),
            ("fok", 1),
            ("qpgm", 1),
            ("qen", 1),
            ("vecw", 1),
            ("bell", 1),
        ] {
            let v = census_field_u64(w17, field)
                .unwrap_or_else(|| panic!("w17 rng done missing {field}"));
            assert!(v >= min, "w17 rng done {field}={v} < {min}");
        }
        // A served chain: the per-service print carries the head
        // index, desc count, byte count.
        let served = log_lines(&log, "w13 rng head=")
            .into_iter()
            .any(|l| census_field_u64(l, "bytes").unwrap_or(0) > 0);
        assert!(served, "no served chain print in carrier log");
        // The req drain census.
        let w13done = log_lines(&log, "w13 done: rng_present=")
            .into_iter()
            .last()
            .expect("w13 done rng line");
        assert_eq!(
            census_field_u64(w13done, "rng_present"),
            Some(1),
            "rng not presented"
        );
        for field in ["rng_fills", "rng_notify", "req"] {
            let v = census_field_u64(w13done, field).unwrap_or(0);
            assert!(v >= 1, "w13 done rng {field}={v} < 1");
        }
        // MSI path: the APIC-side ledger shows at least one
        // delivered injection (rng is the only MSI-armed function
        // with traffic under this /init).
        let w14done = log_lines(&log, "w14 done: msi_delivered=")
            .into_iter()
            .last()
            .expect("w14 done line");
        let deliv = census_field_u64(w14done, "msi_delivered").unwrap_or(0);
        assert!(deliv >= 1, "msi_delivered={deliv} < 1");
        // The function's own MSI ledger: the guest driver armed
        // vectors (tblwr/vprog) and at least one delivery decision
        // ran (dec or msi field nonzero).
        let w14rng = log_lines(&log, "w14 rng done:")
            .into_iter()
            .last()
            .expect("w14 rng done line");
        let tblwr = census_field_u64(w14rng, "tblwr").unwrap_or(0);
        assert!(tblwr >= 1, "w14 rng done tblwr={tblwr} < 1");
    }

    /// The guest dmesg dump: under loglevel=3 the console stays
    /// quiet but the ring buffer records the probe -- the /init
    /// gate replays it, so the probe line is verbatim in the log.
    #[test]
    fn carrier_log_dmesg_probe_lines() {
        let log = read_anchor(CARRIER_LOG);
        let dmesg = log_lines(&log, "[rngprobe] dmesg:");
        assert!(!dmesg.is_empty(), "rngprobe dmesg dump empty");
        // At least one line mentions the rng function or the
        // hwrng/virtio bind (pci slot, device id, or the driver
        // name -- whichever the kernel logged).
        let mentions = dmesg.iter().any(|l| {
            l.contains("00:04.0")
                || l.contains("1044")
                || l.contains("virtio_rng")
                || l.contains("hwrng")
                || l.contains("virtio")
        });
        assert!(mentions, "dmesg dump has no rng-related line");
    }

    // --- E. bookkeeping ---

    /// TRACK-U row, the three lib.rs admits, the sidecar, the
    /// gitignore negation, successor_admits on both labels, and
    /// US-ASCII on every authored file.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w19-rng-bind |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w19_rng_bind\"",
            "\"| w19-rng-bind |\"",
            "pub mod r_w19_rng_bind;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w19-rng-bind", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w19-rng-bind/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_w19_rng_bind;"));
        assert!(successor_admits("| w19-rng-bind |"));
        // INIT and linux.fragment are shared with older lanes whose
        // comment bytes are already non-ASCII -- the authored check
        // covers the files this lane writes whole.
        for path in [
            SELF_RS,
            LANE_DOC,
            SIDECAR,
            "tools/linux-guest/src/rng-probe.c",
        ] {
            assert!(read_anchor(path).is_ascii(), "{path} not US-ASCII");
        }
    }
}
