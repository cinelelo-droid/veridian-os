//! Pins for lane `w22-virtio-console` -- a second virtio device
//! class working end-to-end in the guest: virtio-console (virtio
//! 1.x, device id 3, modern pci id 0x1043). The
//! guest probes PCI fn 00:05.0, negotiates FEATURES_OK+DRIVER_OK,
//! opens /dev/hvc0, and the byte exchange runs both directions:
//! the leg stages `w22-con-rx e2e-mark-0x022` on the receiveq at
//! construction (the guest reads it off hvc0), and the guest's
//! `w22-con-tx e2e-mark-0x022` lands on the transmitq and drains
//! to the host-side `[VMM][hvc0]` sink -- the honest contract,
//! W12Wire/W15_RX_FRAME precedent.
//!
//!   * MODEL (`vmm_smoke/src/virtio/console.rs`, phase 31.3):
//!     `VirtioConsole` over `VirtioPciDevice<2>` -- receiveq (Q_RX)
//!     + transmitq (Q_TX), `CONSOLE_PCI_ID = 0x1043`, the 12-byte
//!     device config (cols/rows), `push_rx` staging + the
//!     `ConsoleSink` emit door. This lane adds the siblings'
//!     `MemGap` ruling verbatim (`set_mem_gap`, overlap check in
//!     both service paths).
//!   * LEG (`vmm_smoke/src/linux_leg.rs`): PCI fn 5 census +
//!     cfg-dispatch arms, the io BAR hit chains (read + write),
//!     the two notify-BAR doorbell pages (NPF -> lazy gmem map ->
//!     service), TX/RX drains on doorbell + serviced-exit + park,
//!     the `W22ConSink` line assembler (one `[VMM][hvc0]` line per
//!     guest text line), and the `w22con done:` census.
//!   * GUEST (`tools/linux-guest/src/w22-con-init.c`, static
//!     init): mounts, virtio-bus + pci5 diag, bounded /dev/hvc0
//!     wait, RX-marker read, TX-marker write, park.
//!   * Opt-in only: every w22 byte rides `w22-virtio-console`;
//!     feature-off is byte-identical (bus 0 dev 5 decodes absent).
//!
//! Canonical evidence:
//! `kernel/logs/w22-virtio-console/carrier-release.host-smp1-m768.log`.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const CONSOLE_RS: &str = "vmm_smoke/src/virtio/console.rs";
    const PCIHOST_RS: &str = "vmm_smoke/src/boot/pcihost.rs";
    const CONINIT: &str = "tools/linux-guest/src/w22-con-init.c";
    const PACK: &str = "tools/linux-guest/pack-w22-con-initramfs.sh";
    const LOG: &str = "kernel/logs/w22-virtio-console/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W22_VIRTIO_CONSOLE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w22-virtio-console.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const CARGO: &str = "vmm_smoke/Cargo.toml";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w22_virtio_console.rs";

    // ---- Model: the device class ---------------------------------

    /// The console model is the sec 5.3 two-queue device with the
    /// modern pci id and the sink door -- the byte-exchange
    /// surface the lane's contract rides on.
    #[test]
    fn model_is_the_console_device() {
        let con = read_anchor(CONSOLE_RS);
        for needle in [
            "pub const CONSOLE_PCI_ID: u16 = 0x1040 + VIRTIO_DEV_CONSOLE;",
            "pub const Q_RX: u16 = 0;",
            "pub const Q_TX: u16 = 1;",
            "pub trait ConsoleSink",
            "fn emit(&mut self, bytes: &[u8])",
            "pub fn push_rx(&mut self",
            "pub fn service_rx(",
            "pub fn service_tx(",
            "pub fn rx_pending_len(&self)",
        ] {
            assert!(con.contains(needle), "console.rs lost {needle}");
        }
    }

    /// The lane's additive model extension: the unbacked-memory gap
    /// ruling, ported verbatim from the blk/net/rng siblings -- a
    /// descriptor overlapping the leg-injected hole fails routed,
    /// never copies a scratch stand-in.
    #[test]
    fn model_carries_the_memgap_ruling() {
        let con = read_anchor(CONSOLE_RS);
        for needle in [
            "MemGap {",
            "index: u16,",
            "console desc overlaps unbacked memory gap",
            "mem_gap: Option<(u64, u64)>",
            "pub fn set_mem_gap(&mut self, lo: u64, hi: u64)",
            "self.mem_gap = Some((lo, hi))",
            "if let Some((lo, hi)) = self.mem_gap",
            "d.addr < hi && d.addr + u64::from(d.len) > lo",
            "ConsoleError::MemGap { index: d.index }",
        ] {
            assert!(con.contains(needle), "console.rs lost {needle}");
        }
    }

    // ---- Leg: enumerate + negotiate + exchange --------------------

    /// PCI-side admits: fn 5 gated on the feature, the census field,
    /// the route arm -- feature-off keeps bus 0 dev 5 absent.
    #[test]
    fn pci_side_binding() {
        let pci = read_anchor(PCIHOST_RS);
        for needle in ["DEV_VIRTIO_CONSOLE", "PciFunc::VirtioConsole", "con"] {
            assert!(pci.contains(needle), "pcihost.rs lost {needle}");
        }
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W22_PCI_DEVNO: u64 = 5;",
            "pcihost::PciRoute::Function(pcihost::PciFunc::VirtioConsole, off) => (4, off)",
            "debug_assert!(u64::from(pcihost::DEV_VIRTIO_CONSOLE) == W22_PCI_DEVNO);",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
    }

    /// The dispatch arms: cfg decode slot 4, the enum variant +
    /// forwarders, both io-BAR hit chains, both notify pages.
    #[test]
    fn dispatch_arms_bound() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "Con(&'a mut console::VirtioConsole<'b>),",
            "Self::Con(d) => d.cfg_read(off, size),",
            "Self::Con(d) => d.cfg_write(off, size, val),",
            "4 if w22_present => {",
            "let con_hit = !blk_hit && !net_hit && !rng_hit && w22_present && {",
            "w22_con.io_write(port, con::io_size(p0) as u8, p1 as u32)",
            "w22_con.io_read(",
            "let nb4 = if w22_present {",
            "w22_notify_base = nb4;",
            // Re-aim (sweep-ext-virtq): the console notify arm
            // dispatches on the decoded `notify_qid == Q_TX`
            // (notify_decode replaced the `page == nb4 + 0x1000`
            // literal).
            "if notify_qid == crate::virtio::console::Q_TX {",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
    }

    /// The byte-exchange machinery: the staged greeting, the sink
    /// door assembling `[VMM][hvc0]` lines, the drains, the census.
    #[test]
    fn byte_exchange_machinery() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W22_RX_GREET: &[u8] = b\"w22-con-rx e2e-mark-0x022\\n\";",
            "w22_con.push_rx(W22_RX_GREET)",
            "=> w22_led.rxst += n as u64,",
            "print(\"[VMM][hvc0] \");",
            "impl ConsoleSink for W22ConSink",
            "fn w22_service_tx(",
            "fn w22_service_rx(",
            "fn w22con_done(present: bool, dev: &console::VirtioConsole, sink: &W22ConSink, c: &W22ConLedger)",
            "print(\"[vmm_smoke] w22con done: present=\");",
            "print(\" st=\");",
            "print_u64(u64::from(dev.transport().device_status()));",
            "print_u64(sink.lines);",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
    }

    /// The ~4.3 KiB model + its 4 KiB RX FIFO live in a static
    /// MaybeUninit pair, not on the domain stack the halt-path
    /// census asserts against -- the `W12_WIRE`/`W15_CEN`
    /// convention, with `addr_of_mut!` for rust_2024_compat.
    #[test]
    fn stack_home_and_gate() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "static mut W22_CFG: core::mem::MaybeUninit<console::ConsoleDeviceCfg>",
            "static mut W22_CON: core::mem::MaybeUninit<console::VirtioConsole<'static>>",
            "core::ptr::addr_of_mut!(W22_CFG)",
            "core::ptr::addr_of_mut!(W22_CON)",
            "w22_con.set_mem_gap(w11_hole_gpa, w11_hole_gpa + 4096);",
            "#[cfg(feature = \"w22-virtio-console\")]",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        let cargo = read_anchor(CARGO);
        assert!(
            cargo.contains("w22-virtio-console = []"),
            "Cargo.toml lost the feature flag"
        );
    }

    // ---- Guest persona -------------------------------------------

    /// The static /init persona: devtmpfs + diag + bounded hvc0
    /// wait, the staged-RX read, the TX-marker write, the park.
    #[test]
    fn guest_persona_contract() {
        let init = read_anchor(CONINIT);
        for needle in [
            "w22 coninit begin",
            "w22 coninit mounts=%d",
            "w22 diag virtio%d status=%s",
            "w22 diag pci5 driver=%s",
            "w22 diag pci5 enable=%s",
            "/dev/hvc0",
            "O_RDWR | O_NOCTTY | O_NONBLOCK",
            "w22 coninit hvc0 open",
            "w22 coninit hvc0 rx n=%d data=%s",
            "w22-con-tx e2e-mark-0x022",
            "w22 coninit hvc0 tx rc=%zd",
            "w22 coninit park",
        ] {
            assert!(init.contains(needle), "w22-con-init missing {needle}");
        }
        let pack = read_anchor(PACK);
        for needle in ["dev/hvc0", "229, 0", "w22-con-init.c"] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    // ---- Canonical log evidence ----------------------------------

    /// The committed carrier log records the lane's evidence
    /// verbatim: enumerate, the io-trace handshake (reset 0x0 ->
    /// ACK 0x1 -> DRIVER 0x3 -> FEATURES_OK 0xb traced; the
    /// DRIVER_OK write lands past the 24-line `w17` trace bound and
    /// is pinned through the io census' `dok=1` instead), the RX
    /// greeting filled into the guest's posted buffer, the guest's
    /// own TX marker drained to the `[VMM][hvc0]` sink, and the
    /// closing census with the exchange counters non-zero.
    /// (Guest-side serial text interleaves with the leg's echo --
    /// the log pins assert the leg-side `[vmm_smoke]`/`[VMM]` lines,
    /// which print clean.)
    #[test]
    fn log_records_the_exchange() {
        let log = read_anchor(LOG);
        for needle in [
            "[vmm_smoke] w22 virtio-console present: pci 00:05.0 id 0x1043",
            "[vmm_smoke] w17 con cfg rd off=0 n=4 v=0x10431af4",
            "[vmm_smoke] w17 con cfg rd off=2 n=2 v=0x1043",
            "[vmm_smoke] w22 bar3 committed gpa=",
            "[vmm_smoke] w17 con io wr off=20 n=1 v=0x0",
            "[vmm_smoke] w17 con io wr off=20 n=1 v=0x1",
            "[vmm_smoke] w17 con io wr off=20 n=1 v=0x3",
            "[vmm_smoke] w17 con io wr off=20 n=1 v=0xb",
            "[vmm_smoke] w22 rx head=0 bytes=26",
            "[vmm_smoke] w22 bell q=0",
            "[vmm_smoke] w22 bell q=1",
            "[VMM][hvc0] w22-con-tx e2e-mark-0x022",
            "[vmm_smoke] w22con done:",
            "[vmm_smoke] w17 con done:",
            "[vmm_smoke] w14 con done:",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "canonical log missing {needle}");
        }
        // The closing census carries the exchange counters -- the
        // bound, verbatim.
        let census = log
            .lines()
            .filter(|l| l.contains("w22con done:"))
            .last()
            .expect("missing w22con census");
        let field = |line: &str, name: &str| -> u64 {
            let at = line
                .find(name)
                .unwrap_or_else(|| panic!("census missing {name}"));
            line[at + name.len()..]
                .split(|c: char| c == ',' || c == ' ')
                .find(|s| !s.is_empty())
                .unwrap_or("0")
                .parse()
                .unwrap_or(0)
        };
        assert_eq!(field(census, "present="), 1, "console fn never presented");
        assert_eq!(field(census, "rxst="), 26, "the 26-byte greeting staged");
        assert!(
            field(census, "rxk=") >= 1,
            "no RX doorbell -- guest never posted buffers"
        );
        assert!(field(census, "rxc=") >= 1, "no RX chain completed");
        assert_eq!(
            field(census, "rxb="),
            26,
            "RX bytes must equal the greeting"
        );
        assert!(
            field(census, "txk=") >= 1,
            "no TX doorbell -- guest never wrote hvc0"
        );
        assert!(
            field(census, "txc=") >= 26,
            "no TX chains -- guest never wrote hvc0"
        );
        assert!(
            field(census, "txb=") >= 50,
            "guest TX bytes must reach the sink"
        );
        assert!(
            field(census, "lines=") >= 2,
            "[VMM][hvc0] lines must cover echo + marker"
        );
        assert_eq!(
            field(census, "rxpend="),
            0,
            "staged RX bytes must fully deliver"
        );
        assert!(
            field(census, "used=") >= 26,
            "used-ring posts must cover the exchange"
        );
        assert_eq!(field(census, "serr="), 0, "service errors must be zero");
        assert_eq!(field(census, "nrst="), 0, "NEEDS_RESET must not latch");
        // The io census carries the negotiation handshake: `dok` is
        // the count of status writes bearing DRIVER_OK (the `v=0xf`
        // write itself lands past the per-slot 24-line trace bound),
        // `fok` the FEATURES_OK writes, `qen` the non-zero queue
        // programs. Same fields the blk/net/rng slots assert.
        let io_census = log
            .lines()
            .filter(|l| l.contains("w17 con done:"))
            .last()
            .expect("missing w17 con census");
        assert_eq!(field(io_census, "dok="), 1, "no DRIVER_OK status write");
        assert!(field(io_census, "fok=") >= 1, "no FEATURES_OK status write");
        assert!(
            field(io_census, "qen=") >= 2,
            "both queues must program non-zero"
        );
        assert!(
            field(io_census, "vecw=") >= 2,
            "MSI-X vector writes must land"
        );
        // Ordering: the greeting staged before the doorbell rang,
        // the doorbell before the sink line.
        let stage = log
            .find("w22 virtio-console present")
            .expect("no present line");
        let rxfill = log.find("w22 rx head=0 bytes=26").expect("no rx fill");
        let sinkline = log
            .find("[VMM][hvc0] w22-con-tx e2e-mark-0x022")
            .expect("no sink line");
        assert!(stage < rxfill, "the greeting must stage before fill");
        assert!(rxfill < sinkline, "RX lands before the guest's TX");
    }

    // ---- Docs + bookkeeping --------------------------------------

    /// The lane doc names the mechanism + evidence verbatim.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "virtio-console",
            "0x1043",
            "hvc0",
            "FEATURES_OK",
            "DRIVER_OK",
            "ConsoleSink",
            "[VMM][hvc0]",
            "w22-con-rx",
            "w22-con-tx",
            "w22con done",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: END row, MODS/ROWS sorted admits, END
    /// decl, sidecar, gitignore negation for the canonical log,
    /// US-ASCII authored bytes.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w22-virtio-console |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w22_virtio_console\"",
            "\"| w22-virtio-console |\"",
            "pub mod r_w22_virtio_console;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w22-virtio-console", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w22-virtio-console/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_w22_virtio_console;"));
        assert!(successor_admits("| w22-virtio-console |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(LANE_DOC).is_ascii(), "lane doc US-ASCII");
        assert!(read_anchor(CONINIT).is_ascii(), "con-init US-ASCII");
    }
}
