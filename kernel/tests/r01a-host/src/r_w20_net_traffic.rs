//! Pins for lane `w20-net-traffic` -- the first real virtio_net
//! packet Tx/Rx through the modeled virtio-pci transport end to end.
//! Root cause named to the instruction, one class, TEST-DOMAIN
//! (vmm_smoke-authored PCI config bytes; ZERO kernel/src bytes):
//!
//!   * F-W20NT-1 (the wedge's surviving half): the authored
//!     `virtio_pci_notify_cap` published `length = 4` -- the size of
//!     ONE doorbell element (`NOTIFY_ELEM_BYTES`) -- where the field
//!     must describe the WHOLE notify region inside BAR1 (one
//!     `notify_off_multiplier`-page stride per queue). Linux's
//!     `vp_modern_probe` maps the region at probe when
//!     `cap.length <= PAGE_SIZE` and then `vp_modern_map_vq_notify`
//!     validates `queue_notify_off * multiplier + 2 <= notify_len`
//!     for EVERY queue: queue 0 passes (`0*0x1000 + 2 <= 4`), queue 1
//!     fails (`1*0x1000 + 2 > 4`) -> `setup_vq` returns -ENOMEM ->
//!     `vp_del_vqs` unwinds the single live queue and the driver
//!     writes status 0x8b (FAILED). Exactly the w19 tip's committed
//!     transcript shape: both queues fully programmed
//!     (size/desc/avail/used/msix verify + notify_off read), then a
//!     ONE-queue teardown -- never a `queue_enable` write
//!     (`qen=0`) -- and why single-queue blk/rng bound while net did
//!     not. Fix: `cap.length` is now `notify_len`
//!     (`NQ * multiplier`, pow2 = the BAR1 size itself), so for NQ=2
//!     the guest takes the per-VQ `pci_iomap_range` path and both
//!     queues map.
//!   * F-W20NT-2 (carrier-down qdisc deactivate): the leg's W12
//!     cfg image reported `status = 0` (LINK_DOWN). With carrier
//!     off, linux's linkwatch runs `dev_deactivate` -- the root
//!     qdisc swaps to noop and every egress drops below
//!     ndo_start_xmit, so the TX avail ring never advances, the
//!     TX notify page is never written (`npf=1`, `txk=0`), and
//!     even a raw AF_PACKET frame silently disappears. On a wire
//!     that serves RX replies and drains TX chains the link is
//!     live by construction: `STATUS_LINK_UP`.
//!   * TX: net-init brings eth0 up (`SIOCSIFADDR` 10.0.2.15 +
//!     `SIOCSIFFLAGS|IFF_UP`), emits a raw AF_PACKET frame that
//!     needs no ARP resolution, then sendto()s three datagrams at
//!     10.0.2.2:9 whose unresolved sends emit real ARP who-has
//!     frames on the TX queue; the doorbell write to BAR1+0x1000
//!     NPFs, the model's `service_tx` drains chains and the census
//!     counts `txk>=1` with frame bytes printed by `w19 tx frame=`.
//!   * RX: the model's own RX path via `W15_RX_FRAME` -- a SYNTHETIC
//!     (authored, not looped-back) ARP reply consumed from the posted
//!     RX buffers when the guest kicks the receive doorbell
//!     (`rxk>=1`, `w19 rx frame=` print, `rxb` drained bytes). The
//!     one-shot reply is served at device-open, before the first
//!     solicitation exists -- unsolicited replies create no
//!     neighbour entry, so the probe target's ARP entry stays
//!     INCOMPLETE by ordering, not by fields (answer-on-demand
//!     injection is successor-lane work).
//!   * IRQ: completions raise MSI-X through `w14_deliver` ->
//!     `lapic.msi_write` (addr=0xfee00000 latch), census `msd>0`.
//!
//! Canonical evidence:
//! `kernel/logs/w20-net-traffic/carrier-release.host-smp1-m768.log`.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use crate::vmm_virtio::pci::{self as vpci, VirtioPciDevice};

    const PCI_RS: &str = "vmm_smoke/src/virtio/pci.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const NETINIT: &str = "tools/linux-guest/src/net-init.c";
    const LOG: &str = "kernel/logs/w20-net-traffic/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W20_NET_TRAFFIC.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w20-net-traffic.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w20_net_traffic.rs";

    // ---- F-W20NT-1: the notify-cap length -------------------------

    /// The defect, pinned at the source: the notify cap's `length`
    /// field is the whole doorbell region (`notify_len`), not the
    /// single-element size. The explaining comment stays -- it is
    /// the lane's mechanism record in the device image itself.
    #[test]
    fn notify_cap_length_is_the_region() {
        let src = read_anchor(PCI_RS);
        for needle in [
            "let notify_len = (NQ as u64 * NOTIFY_MULTIPLIER as u64).next_power_of_two() as u32;",
            "bar_size[NOTIFY_BAR] = notify_len;",
            "vp_modern_map_vq_notify` -- a 4-byte length let queue 0",
            "            notify_len,",
            "NOTIFY_MULTIPLIER: u32 = 0x1000;",
        ] {
            assert!(src.contains(needle), "pci.rs lost {needle}");
        }
    }

    /// Emitted bytes: a two-queue device publishes cap.length =
    /// NQ*multiplier (0x2000), a one-queue device publishes the
    /// pow2'd single page (0x1000) -- both readable straight out of
    /// the config space the guest walks.
    #[test]
    fn emitted_notify_length_covers_every_queue() {
        let d2: VirtioPciDevice<'static, 2> =
            VirtioPciDevice::new(0x1041, 0x0180_00, &[], 0, 8, 0x1_0000);
        assert_eq!(
            d2.cfg_read(vpci::CAP_NOTIFY_OFF as u16 + 12, 4)
                .expect("notify cap length read"),
            2 * vpci::NOTIFY_MULTIPLIER,
            "nq=2: cap length must cover queue 1's notify page"
        );
        assert_eq!(
            d2.cfg_read(vpci::CAP_NOTIFY_OFF as u16 + 16, 4)
                .expect("multiplier read"),
            vpci::NOTIFY_MULTIPLIER,
            "notify_off_multiplier -- one page per queue"
        );
        let d1: VirtioPciDevice<'static, 1> =
            VirtioPciDevice::new(0x1041, 0x0180_00, &[], 0, 8, 0x1_0000);
        assert_eq!(
            d1.cfg_read(vpci::CAP_NOTIFY_OFF as u16 + 12, 4)
                .expect("notify cap length read"),
            vpci::NOTIFY_MULTIPLIER,
            "nq=1: one page, matching the old whole-map probe path"
        );
        // The upstream bound itself, re-derived against the emitted
        // value: off*mult + 2 <= length for every queue.
        let len = d2.cfg_read(vpci::CAP_NOTIFY_OFF as u16 + 12, 4).unwrap() as u64;
        for q in 0..2u64 {
            assert!(
                q * u64::from(vpci::NOTIFY_MULTIPLIER) + 2 <= len,
                "queue {q} notify page out of the advertised region"
            );
        }
    }

    // ---- F-W20NT-2: carrier state + the hardened marks ----------

    /// The leg advertises LINK_UP on the wired backend -- the
    /// guest keeps its qdisc and the TX path runs. net-init's
    /// markers hit COM1 raw first, so a jammed console/tty path
    /// can no longer starve the evidence stream mid-program.
    #[test]
    fn carrier_up_and_marks_hardened() {
        let leg = read_anchor(LEG_RS);
        for needle in ["net::NetDeviceCfg::new(net::LEG_MAC, net::STATUS_LINK_UP)"] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        let netinit = read_anchor(NETINIT);
        for needle in [
            "com1_raw(msg);",
            "O_WRONLY | O_NOCTTY | O_NONBLOCK",
            "AF_PACKET",
            "w19 netinit rawtx rc=",
            "netinit carrier=",
            "strstr(tmp,",
            "w19 netinit ifup",
            "w19 netinit park",
            "SIOCSIFADDR",
            "/sys/bus/virtio/devices",
            "ioperm(0x3f8",
        ] {
            assert!(netinit.contains(needle), "net-init missing {needle}");
        }
    }

    // ---- Canonical log evidence ----------------------------------

    /// The canonical carrier log records the frame flow end to end:
    /// the probe completes (dok=1, queues enabled), the guest brings
    /// eth0 up, TX descriptors drain (txk>=1 with frame bytes), the
    /// model serves its RX frame (rxk>=1, drained bytes), MSI-X
    /// delivery latched through the LAPIC (msd>0), and the run
    /// closes through teardown.
    #[test]
    fn log_records_real_frame_flow() {
        let log = read_anchor(LOG);
        for needle in [
            "w15net done:",
            "w19 tx frame=",
            "w19 rx frame=",
            "w19 bell q=1",
            "w19 bell q=0",
            "w14 irq inject addr=0xfee00000",
            "veridian-ldd guest: w19 netinit ifup",
            "veridian-ldd guest: w19 netinit park",
            "veridian-ldd guest: w19 netinit rawtx rc=",
            "veridian-ldd guest: w19 netinit carrier=1",
            "veridian-ldd guest: w19 netinit netdev begin",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "canonical log missing {needle}");
        }
        let census = log
            .lines()
            .filter(|l| l.contains("w15net done:"))
            .last()
            .expect("missing w15net census");
        let field = |name: &str| -> u64 {
            let at = census
                .find(name)
                .unwrap_or_else(|| panic!("census missing {name}"));
            census[at + name.len()..]
                .split(|c: char| c == ',' || c == ' ')
                .find(|s| !s.is_empty())
                .unwrap_or("0")
                .parse()
                .unwrap_or(0)
        };
        assert_eq!(field("dok="), 1, "DRIVER_OK must land -- probe completes");
        assert!(
            field("qen=") >= 2,
            "both net queues enabled (rx+tx), got {}",
            field("qen=")
        );
        assert!(
            field("txk=") >= 1,
            "tx doorbells drained (guest ARP/UDP), got {}",
            field("txk=")
        );
        assert!(
            field("rxk=") >= 1,
            "rx doorbells served (guest RX post), got {}",
            field("rxk=")
        );
        assert!(
            field("msd=") >= 1,
            "MSI-X deliveries latched through 0xfee00000, got {}",
            field("msd=")
        );
        assert!(
            field("rxf=") >= 1 && field("rxb=") >= 42,
            "the synthetic ARP reply must land in guest buffers"
        );
    }

    // ---- Docs + bookkeeping --------------------------------------

    /// The lane doc names the mechanism + evidence verbatim.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "vp_modern_map_vq_notify",
            "notify_len",
            "NOTIFY_ELEM_BYTES",
            "txk",
            "rxk",
            "0xfee00000",
            "SYNTHETIC",
            "LINK_UP",
            "noop",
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
            tracker.contains("| w20-net-traffic |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w20_net_traffic\"",
            "\"| w20-net-traffic |\"",
            "pub mod r_w20_net_traffic;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w20-net-traffic", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w20-net-traffic/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_w20_net_traffic;"));
        assert!(successor_admits("| w20-net-traffic |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(LANE_DOC).is_ascii(), "lane doc US-ASCII");
        assert!(read_anchor(NETINIT).is_ascii(), "net-init US-ASCII");
    }
}
