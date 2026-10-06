//! Lane `w19-net-traffic`: the first real virtio_net packet
//! through the model end-to-end. w17-userspace-bind proved the
//! virtio_net negotiation leg (features -> FEATURES_OK ->
//! queue program -> DRIVER_OK never reached: `qen=0 dok=0`,
//! `txk=0 rxk=0`) but zero traffic. This lane names the stall
//! and pushes frames both directions:
//!
//! - the queue-program register split (`qsel`/`qsz`/`noff`/
//!   `qnd`/`rst`) plus the datapath ledger (`npf`/`atx`/`arx`/
//!   `dsc`/`etx`/`erx`) on `W15NetCensus` so a stalled bind
//!   names its exact register and queue,
//! - the frame-byte trace: `W12Wire::tx_head` captures the
//!   first 64 bytes of every guest TX chain and the
//!   service arms print `w19 tx frame=`/`w19 rx frame=`
//!   verbatim,
//! - the interface-up program: `tools/linux-guest/src/
//!   net-init.c` is a static guest init that brings eth0 up
//!   by ioctl (SIOCGIFINDEX -> SIOCSIFADDR 10.0.2.15/24 ->
//!   SIOCSIFFLAGS|IFF_UP) and emits UDP probes at the
//!   10.0.2.2 gateway -- the test-domain decision the brief
//!   names, since the stock initramfs has no ip/ifconfig/
//!   shell,
//! - `W15NetCensus` moved off-frame to `static mut W15_CEN`
//!   (the merged legs' locals tipped the domain's 8-page
//!   stack past its floor on the map_range chain --
//!   #PF-EMERG at the run's first carrier attempt),
//! - the packed w19 initramfs: `pack-net-initramfs.sh`
//!   emits a newc cpio carrying the static init.
//!
//! Pins bind the mechanism (register-class arms ordered
//! before the range fallthroughs, the service-arm ledger
//! cells, the ioctls in order, the cpio recipe) and the
//! bookkeeping row.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const NETINIT: &str = "tools/linux-guest/src/net-init.c";
    const PACK: &str = "tools/linux-guest/pack-net-initramfs.sh";
    const LANE_DOC: &str = "docs/tracku/W19_NET_TRAFFIC.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w19-net-traffic.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const CANON_LOG: &str = "kernel/logs/w19-net-traffic/carrier-release.host-smp1-m768.log";

    /// Brace-balanced extraction, same contract as the deep-audit
    /// file's `function`: from `name` through the closing `}`.
    fn function<'a>(text: &'a str, name: &str) -> &'a str {
        let start = text.find(name).unwrap_or_else(|| panic!("missing {name}"));
        let body = start + text[start..].find('{').unwrap();
        let mut depth = 0;
        for (offset, ch) in text[body..].char_indices() {
            match ch {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return &text[start..body + offset + 1];
                    }
                }
                _ => {}
            }
        }
        panic!("unclosed {name}")
    }

    /// Whitespace-free copy for order pins.
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn ordered(body: &str, needles: &[&str]) {
        let compact = flat(body);
        let mut at = 0usize;
        for needle in needles {
            let folded: String = needle.chars().filter(|c| !c.is_whitespace()).collect();
            let found = compact[at..]
                .find(&folded)
                .unwrap_or_else(|| panic!("missing `{needle}` after offset {at}"));
            at += found + folded.len();
        }
    }

    /// The queue-program field split sits BEFORE the range
    /// fallthroughs (`<0x38` -> qpgm, `<0x40` -> isr) inside
    /// `w15_io_class`, so the named registers take their own
    /// counters instead of folding into the merged totals.
    #[test]
    fn queue_program_fields_split_before_ranges() {
        let leg = read_anchor(LEG_RS);
        let cls = function(&leg, "fn w15_io_class");
        ordered(
            cls,
            &[
                "_ if off == 0x16 => c.qsel += 1",
                "_ if off == 0x18 => c.qsz += 1",
                "_ if off == 0x1E => c.noff += 1",
                "_ if off == 0x38 => c.qnd += 1",
                "_ if off == 0x3A => c.rst += 1",
                "_ if off < 0x0C => c.dfeat += 1",
                "_ if off < 0x10 => c.acc += 1",
                "_ if off < 0x38 => c.qpgm += 1",
                "_ if off < 0x40",
                "_ => c.dcfg += 1",
            ],
        );
        // The census carries every new cell.
        for field in [
            "qsel: u64",
            "qsz: u64",
            "noff: u64",
            "qnd: u64",
            "rst: u64",
            "npf: u64",
            "atx: u64",
            "arx: u64",
            "dsc: u64",
            "etx: u64",
            "erx: u64",
            "txhd: u64",
            "rxhd: u64",
        ] {
            assert!(leg.contains(field), "census missing {field}");
        }
        // The trace budgets ride past the whole negotiation.
        assert!(leg.contains("c.tr_cfg >= 256"));
        assert!(leg.contains("c.tr_io >= 256"));
    }

    /// The datapath ledger: every doorbell NPF on the net queues
    /// counts, the txq page bumps `txk` then services, the rxq
    /// page arms `rx_armed` and services RX; the service arms
    /// count attempts/descs/errors and print the bounded frame
    /// dumps.
    #[test]
    fn doorbell_dispatch_and_service_ledger() {
        let leg = read_anchor(LEG_RS);
        // The NPF window: npf ledger -> page map -> txq kick +
        // service -> rxq kick + arm + RX service, in order.
        let npf = &leg[leg.find("w15_cen.npf += 1").unwrap()..];
        let npf = &npf[..npf.find("w12_service_rx").unwrap() + 200];
        ordered(
            npf,
            &[
                "let page_bit",
                // Re-aim (sweep-ext-virtq): the txq arm dispatches on
                // the decoded `notify_qid == Q_TX` (notify_decode
                // replaced the `page == nb2 + 0x1000` literal).
                "if notify_qid == crate::virtio::net::Q_TX",
                "w15_cen.txk += 1",
                "w19 bell q=1 gpa=",
                "w12_service(",
                "w15_cen.rxk += 1",
                "w19 bell q=0 gpa=",
                "w12_wire.rx_armed = true",
                "w12_service_rx(",
            ],
        );
        // The service arms ledger attempts, descs, and errors.
        let svc = function(&leg, "fn w12_service");
        ordered(
            svc,
            &[
                "cen.atx += 1",
                "cen.dsc += c.descs as u64",
                "cen.txhd < 2",
                "w19 tx frame=",
                "cen.etx += 1",
            ],
        );
        let svc_rx = function(&leg, "fn w12_service_rx");
        ordered(
            svc_rx,
            &[
                "cen.arx += 1",
                "cen.rxhd < 2",
                "w19 rx frame=",
                "cen.erx += 1",
            ],
        );
        // The wire captures the frame head verbatim.
        let wire = function(&leg, "impl NetBackend for W12Wire");
        ordered(
            wire,
            &[
                "let room = self.tx_head.len() - self.tx_head_len",
                "copy_from_slice(&bytes[..n])",
                "self.tx_head_len += n",
            ],
        );
        assert!(leg.contains("tx_head: [u8; 64]"));
    }

    /// The census moved off-frame: `static mut W15_CEN` with the
    /// `addr_of_mut` scratch pattern (the w14-userfault-thread7
    /// bound names the stack floor), and the done line prints
    /// every new cell.
    #[test]
    fn census_is_static_scratch_and_line_is_complete() {
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains("static mut W15_CEN: W15NetCensus"));
        assert!(leg.contains("addr_of_mut!(W15_CEN)"));
        let done = function(&leg, "fn w15net_done");
        for cell in [
            " qsel=", " qsz=", " noff=", " qnd=", " rst=", " npf=", " atx=", " arx=", " dsc=",
            " etx=", " erx=", " txk=", " rxk=", " msd=", " b0=", " b1=", " cmd=", " nrst=",
        ] {
            assert!(done.contains(cell), "done line missing {cell}");
        }
    }

    /// The interface-up program: net-init brings eth0 up by
    /// ioctl (no shell, no ip binary -- the named test-domain
    /// decision), assigns 10.0.2.15/24, probes the gateway, and
    /// parks. Every step is a source-pinned ioctl/sendto.
    #[test]
    fn net_init_brings_interface_up_and_probes() {
        let c = read_anchor(NETINIT);
        ordered(
            &c,
            &[
                "socket(AF_INET, SOCK_DGRAM, 0)",
                "SIOCGIFINDEX",
                "SIOCGIFHWADDR",
                "SIOCSIFADDR",
                "SIOCSIFNETMASK",
                "SIOCGIFFLAGS",
                "IFF_UP | IFF_RUNNING",
                "SIOCSIFFLAGS",
                "w19 netinit ifup",
                "sendto(",
                "w19 netinit tx n=",
                "w19 netinit park",
                "for (;;) pause()",
            ],
        );
        // Guest addr + gateway match the W15_RX_FRAME exchange.
        assert!(c.contains("0x0a00020f"), "10.0.2.15 s_addr");
        assert!(c.contains("0xffffff00"), "/24 netmask");
        assert!(c.contains("10.0.2.2"), "gateway probe target");
        // The serial markers reach COM1 raw, not just console.
        assert!(c.contains("ioperm(0x3f8"));
    }

    /// The initramfs recipe: static gcc build of net-init into
    /// a newc cpio with the same dev node set the stock image
    /// carries (console/null/ttyS0).
    #[test]
    fn pack_tool_emits_bootable_newc_cpio() {
        let sh = read_anchor(PACK);
        ordered(
            &sh,
            &[
                "w19-net-initramfs",
                "gcc -static",
                "net-init.c",
                "newc",
                "dev/console",
                "dev/null",
                "dev/ttyS0",
                "TRAILER!!!",
            ],
        );
    }

    /// Lane bookkeeping: MODS/ROWS/END admits, TRACK-U row,
    /// .gitignore negation, lane doc + sidecar present and ASCII.
    #[test]
    fn lane_bookkeeping_admitted_and_ascii() {
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_w19_net_traffic\""));
        assert!(lib.contains("\"| w19-net-traffic |\""));
        assert!(lib.contains("pub mod r_w19_net_traffic;"));
        assert!(successor_admits("pub mod r_w19_net_traffic;"));
        assert!(successor_admits("| w19-net-traffic |"));
        assert!(read_anchor(TRACKER).contains("| w19-net-traffic |"));
        assert!(
            read_anchor(GITIGNORE).contains("!kernel/logs/w19-net-traffic/**/*.log"),
            "gitignore negation missing"
        );
        let doc = read_anchor(LANE_DOC);
        for needle in ["virtio_net", "txk", "rxk", "net-init", "10.0.2.15"] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w19_net_traffic.rs",
            NETINIT,
            PACK,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        // The canonical log exists and is committed-visible.
        assert!(anchor_path(CANON_LOG).exists(), "canonical log absent");
    }
}
