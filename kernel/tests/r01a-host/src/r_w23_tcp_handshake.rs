//! Pins for lane `w23-tcp-handshake` -- the guest's first real
//! TCP session over virtio_net: SOCK_STREAM connect to the wire's
//! served endpoint, the 3-way handshake, data both ways, and the
//! orderly FIN/ACK close -- all e2e inside the guest under
//! vmm_smoke.
//!
//! The peer side is SYNTHESIZED by the wire (the same
//! answer-on-demand doctrine the w21 ARP/ICMP legs ship: the
//! wire answers as a faithful peer -- not loopback, not a real
//! NIC), and every stage names itself in the census:
//!
//!   * WIRE (vmm_smoke, test-domain): `end_tx_frame` classifies
//!     IPv4 proto-6 frames to 10.0.2.2 with dport
//!     `W23_SVC_PORT` (7) as segments of the served session.
//!     Guest segments are accepted only when the TCP checksum
//!     over pseudo-header + segment folds to zero (a real peer
//!     drops bad-checksum segments silently -- `tcb` counts
//!     them). The peer's state walk: listen -> syn_rcvd (SYN
//!     stages a SYN-ACK carrying the wire's own ISN
//!     `0x7723_0000`, ack = guest seq+1, MSS 1460, window
//!     29200, checksums recomputed) -> established on the
//!     completing ACK -> on each data segment an ACK plus a
//!     staged `W23_REPLY` PSH|ACK (two packets -- the legible
//!     pairing) -> last_ack on the guest FIN (one FIN|ACK
//!     answering ACK-of-FIN + the peer's FIN) -> closed on the
//!     final ACK. In-order delivery only -- out-of-order
//!     reassembly is the lane's named bound (`tux`/`tdp` make
//!     any deviation loud, never silent).
//!   * GUEST (net-init, initramfs): after the w21 ARP/ICMP
//!     blocks, a SOCK_STREAM socket connects (non-blocking +
//!     poll, bounded 30s) to 10.0.2.2:7, send()s
//!     "veridian w23 tcp data\n", recv()s the staged reply
//!     (payload printed verbatim hex), shutdown(SHUT_WR) sends
//!     the guest FIN, recv()==0 observes the peer's FIN; the
//!     guest TCP stack emits the final ACK itself on FIN|ACK
//!     receipt (the TIME_WAIT transition) -- `close()` emits
//!     no segment.
//!   * CENSUS: the `w15net done:` line carries the peer ledger
//!     -- `tsy` SYNs seen / `sya` SYN-ACKs staged / `tes`
//!     handshakes completed / `tdt` data segments seen / `tka`
//!     ACKs staged / `trp` replies pushed / `tfi` guest FINs /
//!     `tfa` FIN|ACKs staged / `tcl` closes confirmed / `tux`
//!     unexpected / `trs` guest RSTs / `tcb` checksum drops /
//!     `tdp` duplicate seq re-acks.
//!
//! Canonical evidence:
//! `kernel/logs/w23-tcp-handshake/carrier-release.host-smp1-m768.log`.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const NETINIT: &str = "tools/linux-guest/src/net-init.c";
    const LOG: &str = "kernel/logs/w23-tcp-handshake/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W23_TCP_HANDSHAKE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w23-tcp-handshake.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w23_tcp_handshake.rs";

    // ---- Wire: the synthesized peer ------------------------------

    /// The mechanism, pinned at the source: TCP constants, the
    /// peer state fields, and the checksum-verified classifier
    /// that only answers observed segments of the served
    /// session.
    #[test]
    fn wire_peer_is_synthesized_honestly() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W23_SVC_PORT: u16 = 7;",
            "const W23_ISN: u32 = 0x7723_0000;",
            "const W23_WIN: u16 = 29200;",
            "const W23_REPLY: &[u8] = b\"veridian w23 tcp reply\\n\";",
            "const W23_FIN: u8 = 0x01;",
            "const W23_SYN: u8 = 0x02;",
            "const W23_RST: u8 = 0x04;",
            "const W23_PSH: u8 = 0x08;",
            "const W23_ACK: u8 = 0x10;",
            "fn w23_tcp_cksum(sip: &[u8; 4], dip: &[u8; 4], seg: &[u8]) -> u16",
            "fn w23_tcp_seg(",
            "tcp_st: u8",
            "tcp_lport: u16",
            "tcp_gnxt: u32",
            "tcp_wnxt: u32",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
    }

    /// A real peer drops bad-checksum segments: the accept gate
    /// pins the pseudo-header check and the silent drop.
    #[test]
    fn wire_validates_tcp_checksum() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "ph[9] = 6; // IPPROTO_TCP",
            "w23_tcp_cksum(&gip, &W21_GW_IP, &f[t..seg_end]) != 0",
            "self.tcp_ckb += 1;",
            "[vmm_smoke] w23 tcp ckbad seq=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
    }

    /// The SYN-ACK the wire stages: the wire's own ISN, ack =
    /// guest seq + 1, SYN|ACK flags, the MSS option a real
    /// peer's SYN-ACK carries.
    #[test]
    fn wire_stages_synack() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "self.tcp_gnxt = seq.wrapping_add(1);",
            "self.tcp_wnxt = W23_ISN.wrapping_add(1);",
            "W23_SYN | W23_ACK",
            "[vmm_smoke] w23 tcp synack seq=",
            "self.tcp_sya += 1;",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
    }

    /// The established transition on the completing ACK, the
    /// data-segment ACK + staged reply pairing, and the
    /// FIN|ACK + final-ACK close walk.
    #[test]
    fn wire_walks_the_session() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "self.tcp_st = 2;",
            "self.tcp_est += 1;",
            "[vmm_smoke] w23 tcp estab seq=",
            "[vmm_smoke] w23 tcp data n=",
            "W23_PSH | W23_ACK",
            "self.tcp_rpl += 1;",
            "[vmm_smoke] w23 tcp fin seq=",
            "W23_FIN | W23_ACK",
            "self.tcp_fna += 1;",
            "self.tcp_st = 3;",
            "self.tcp_st = 4;",
            "self.tcp_cls += 1;",
            "[vmm_smoke] w23 tcp closed",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
    }

    /// The census line carries the synthesized-peer ledger.
    #[test]
    fn census_ledger_fields() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "print(\" tsy=\");",
            "print(\" sya=\");",
            "print(\" tes=\");",
            "print(\" tdt=\");",
            "print(\" tka=\");",
            "print(\" trp=\");",
            "print(\" tfi=\");",
            "print(\" tfa=\");",
            "print(\" tcl=\");",
            "print(\" tux=\");",
            "print(\" trs=\");",
            "print(\" tcb=\");",
            "print(\" tdp=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
    }

    // ---- Guest evidence ------------------------------------------

    /// net-init drives the full session: SOCK_STREAM socket,
    /// bounded connect to 10.0.2.2:7, send/recv, the shutdown
    /// FIN, recv()==0 on the peer's FIN, close, and the
    /// /proc/net/tcp post-session view.
    #[test]
    fn guest_drives_tcp_session() {
        let netinit = read_anchor(NETINIT);
        for needle in [
            "SOCK_STREAM, IPPROTO_TCP",
            "dst.sin_port = htons(7);",
            "veridian-ldd guest: w23 connect ",
            "veridian w23 tcp data",
            "w23 send ",
            "w23 recv ",
            "rxd=%s",
            "shutdown(ts, SHUT_WR)",
            "w23 shutw ",
            "w23 eof ",
            "w23 close ",
            "w23 tcpdump begin",
            "w23 done",
            "w19 netinit park",
        ] {
            assert!(netinit.contains(needle), "net-init missing {needle}");
        }
    }

    // ---- Canonical log evidence ----------------------------------

    /// The committed carrier log records every stage verbatim:
    /// the guest's SYN tx bytes, the staged SYN-ACK, the
    /// completing ACK's estab line, data tx and the reply push,
    /// the guest's FIN and the staged FIN|ACK, the confirmed
    /// close -- and the guest-side markers pairing each stage.
    /// Ordering is asserted, and the census ledger proves the
    /// session shape (one handshake, both directions of data,
    /// both directions of FIN, zero anomalies).
    #[test]
    fn log_records_full_session() {
        let log = read_anchor(LOG);
        for needle in [
            "veridian-ldd guest: w23 connect pr=1 err=0",
            "[vmm_smoke] w23 tcp syn seg=0x",
            "[vmm_smoke] w23 tcp synack seq=0x77230000",
            "[vmm_smoke] w23 tcp estab seq=",
            "veridian-ldd guest: w23 send rc=22",
            "[vmm_smoke] w23 tcp data n=22",
            "[vmm_smoke] w23 tcp ack staged",
            "[vmm_smoke] w23 tcp reply n=23 staged",
            "veridian-ldd guest: w23 recv rc=23",
            "veridian-ldd guest: w23 rxd=766572696469616e2077323320746370207265706c790a",
            "veridian-ldd guest: w23 shutw rc=0",
            "[vmm_smoke] w23 tcp fin seq=",
            "[vmm_smoke] w23 tcp finack staged",
            "veridian-ldd guest: w23 eof rc=0",
            "veridian-ldd guest: w23 close rc=0",
            "[vmm_smoke] w23 tcp closed",
            "veridian-ldd guest: w23 done",
            "w15net done:",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "canonical log missing {needle}");
        }
        // ordering: the session's stages in sequence.
        let at = |n: &str| -> usize { log.find(n).unwrap_or_else(|| panic!("log missing {n}")) };
        let syn = at("[vmm_smoke] w23 tcp syn seg=");
        let sya = at("[vmm_smoke] w23 tcp synack seq=");
        let est = at("[vmm_smoke] w23 tcp estab seq=");
        let dat = at("[vmm_smoke] w23 tcp data n=22");
        let rpl = at("[vmm_smoke] w23 tcp reply n=23 staged");
        let fin = at("[vmm_smoke] w23 tcp fin seq=");
        let fna = at("[vmm_smoke] w23 tcp finack staged");
        let cls = at("[vmm_smoke] w23 tcp closed");
        assert!(syn < sya, "SYN-ACK must follow the guest's SYN");
        assert!(sya < est, "estab must follow the staged SYN-ACK");
        assert!(est < dat, "data must follow the handshake");
        assert!(dat < rpl, "the reply must follow the data ACK");
        assert!(rpl < fin, "the guest FIN must follow the reply");
        assert!(fin < fna, "FIN|ACK must follow the guest's FIN");
        assert!(fna < cls, "the close confirms after FIN|ACK");
        // the census ledger -- a clean session's shape.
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
        assert!(field("tsy=") >= 1, "a SYN was observed");
        assert_eq!(field("sya="), field("tsy="), "every SYN answered");
        assert_eq!(field("tes="), 1, "exactly one handshake");
        assert!(field("tdt=") >= 1, "the data segment was observed");
        assert!(field("trp=") >= 1, "the reply was pushed");
        assert_eq!(field("tfi="), 1, "one guest FIN");
        assert_eq!(field("tfa="), 1, "one FIN|ACK staged");
        assert_eq!(field("tcl="), 1, "the close confirmed");
        assert_eq!(field("trs="), 0, "no guest RST -- clean walk");
        assert_eq!(
            field("tcb="),
            0,
            "no bad checksums -- the stack's bytes were right"
        );
        assert_eq!(field("tux="), 0, "no unexpected segments");
    }

    // ---- Docs + bookkeeping --------------------------------------

    /// The lane doc names the mechanism + the synthesized-vs-real
    /// attribution verbatim.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "SYNTHESIZED",
            "10.0.2.2",
            "SYN-ACK",
            "tsy",
            "tcl",
            "three-way",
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
            tracker.contains("| w23-tcp-handshake |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w23_tcp_handshake\"",
            "\"| w23-tcp-handshake |\"",
            "pub mod r_w23_tcp_handshake;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w23-tcp-handshake", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w23-tcp-handshake/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_w23_tcp_handshake;"));
        assert!(successor_admits("| w23-tcp-handshake |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(LANE_DOC).is_ascii(), "lane doc US-ASCII");
        assert!(read_anchor(NETINIT).is_ascii(), "net-init US-ASCII");
    }
}
