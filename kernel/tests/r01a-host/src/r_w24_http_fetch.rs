//! Pins for lane `w24-http-fetch` -- the guest's first real
//! HTTP exchange over virtio_net: a second SOCK_STREAM
//! connection to the wire's served endpoint 10.0.2.2:80, a real
//! `GET /w24` request, and a staged HTTP/1.0 200 response the
//! guest reads to EOF and parses -- all e2e inside the guest
//! under vmm_smoke.
//!
//! The peer side is SYNTHESIZED by the wire (the w21
//! answer-on-demand doctrine, extended to a bounded SECOND
//! tracked connection per service -- the :7 peer of
//! `w23-tcp-handshake` is byte-identical, its single-connection
//! invariant untouched):
//!
//!   * WIRE (vmm_smoke, test-domain): `end_tx_frame` classifies
//!     IPv4 proto-6 frames to 10.0.2.2 with dport
//!     `W24_HTTP_PORT` (80) into the :80 session machine -- own
//!     endpoint (`http_lport`/`http_gip`), own seq edges
//!     (`http_gnxt`/`http_wnxt`), own ledger. SYN -> SYN-ACK
//!     (ISN `0x7724_0000` + session offset, MSS 1460, window
//!     29200, full checksums) -> established -> the GET request
//!     parsed (`GET /w24` -> 200; else an honest 404,
//!     `Content-Length: 0`) -> the response staged as headers +
//!     two body segments (PSH|ACK each, `Content-Length`
//!     computed from `W24_BODY.len()` so the header can never
//!     disagree with the wire) + the peer's FIN|ACK -- the
//!     server-initiated HTTP/1.0 close -> the guest's FIN
//!     ACKed -> closed. In-order only; out-of-order is `hux`,
//!     the named bound.
//!   * GUEST (net-init, initramfs): after the w23 block's
//!     `w23 done`, a SOCK_STREAM socket connects (non-blocking +
//!     poll, bounded 30s) to 10.0.2.2:80, send()s the 37-byte
//!     request, recv()s to `recv()==0` (the wire's FIN), parses
//!     the status line (`HTTP/1.0 200`) and `Content-Length`
//!     and checks the body byte count against it, then close().
//!   * CENSUS: the `w15net done:` line carries the :80 ledger
//!     after the :7 ledger -- `hcn` sessions served / `hsy`
//!     SYNs / `hya` SYN-ACKs staged / `hes` established / `hrq`
//!     request segments / `hbd` non-`GET /w24` requests / `hsg`
//!     response data segments staged / `hak` closing ACKs /
//!     `hfa` FIN|ACKs staged / `hcl` closes confirmed / `hux`
//!     unexpected / `hrs` RSTs / `hcb` checksum drops / `hdp`
//!     duplicate re-acks.
//!
//! Canonical evidence:
//! `kernel/logs/w24-http-fetch/carrier-release.host-smp1-m768.log`.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const NETINIT: &str = "tools/linux-guest/src/net-init.c";
    const LOG: &str = "kernel/logs/w24-http-fetch/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W24_HTTP_FETCH.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w24-http-fetch.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w24_http_fetch.rs";

    // ---- Wire: the synthesized :80 peer --------------------------

    /// The mechanism, pinned at the source: the second served
    /// endpoint's constants, its own session state fields, and
    /// the segment builder + checksum gate it shares doctrine
    /// with.
    #[test]
    fn wire_peer_is_synthesized_honestly() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W24_HTTP_PORT: u16 = 80;",
            "const W24_ISN: u32 = 0x7724_0000;",
            "const W24_BODY: &[u8] = b\"veridian w24 http fetch body -- wire-served\\n\";",
            "const W24_PATH: &[u8] = b\"/w24\";",
            "fn w24_tcp_seg(",
            "fn w24_http_head(",
            "http_st: u8",
            "http_lport: u16",
            "http_gnxt: u32",
            "http_wnxt: u32",
            "http_conn: u64",
            "else if dport == W24_HTTP_PORT",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
    }

    /// A real peer drops bad-checksum segments -- the :80 accept
    /// gate pins the same fold and its own `hcb` ledger.
    #[test]
    fn wire_validates_tcp_checksum() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "w23_tcp_cksum(&gip, &W21_GW_IP, &f[t..seg_end]) != 0",
            "self.http_ckb += 1;",
            "[vmm_smoke] w24 http ckbad seq=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
    }

    /// The SYN-ACK the wire stages: a per-session ISN offset
    /// from `W24_ISN` (seqs never alias across connections),
    /// ack = guest seq + 1, SYN|ACK, the MSS option.
    #[test]
    fn wire_stages_synack() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "self.http_gnxt = seq.wrapping_add(1);",
            "W24_ISN",
            "self.http_wnxt = isn.wrapping_add(1);",
            "self.http_st = 1;",
            "self.http_sya += 1;",
            "[vmm_smoke] w24 http synack seq=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
    }

    /// The request-line parse + the staged response: `GET /w24`
    /// earns the 200; the response is headers + two body
    /// segments + the peer's FIN|ACK (the server-initiated
    /// close); the guest's own FIN confirms closed.
    #[test]
    fn wire_walks_the_session() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "self.http_st = 2;",
            "self.http_est += 1;",
            "[vmm_smoke] w24 http estab seq=",
            "self.http_req += 1;",
            "[vmm_smoke] w24 http req n=",
            "req.starts_with(b\"GET \")",
            "self.http_bad += 1;",
            "w24 http req path=",
            "self.http_seg += 1;",
            "[vmm_smoke] w24 http seg seq=",
            "W23_FIN | W23_ACK",
            "self.http_fna += 1;",
            "[vmm_smoke] w24 http finack staged",
            "self.http_st = 3;",
            "self.http_st = 4;",
            "self.http_cls += 1;",
            "[vmm_smoke] w24 http closed",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
    }

    /// The Content-Length the wire emits is computed from the
    /// served body's own length -- the header cannot disagree
    /// with the bytes.
    #[test]
    fn wire_content_length_is_computed() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "b\"HTTP/1.0 200 OK\\r\\n\"",
            "b\"HTTP/1.0 404 Not Found\\r\\n\"",
            "b\"Content-Length: \"",
            "let mut v = body.len();",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        // The digits loop really reads body.len() -- the head
        // builder's own arithmetic, not a literal.
        let at = leg.find("fn w24_http_head(").expect("head builder gone");
        let body = &leg[at..at + 1600];
        assert!(
            body.contains("body.len()") && body.contains("b'0'"),
            "the Content-Length is not computed from the body"
        );
    }

    /// The census line carries the :80 peer ledger after the :7
    /// ledger.
    #[test]
    fn census_ledger_fields() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "print(\" hcn=\");",
            "print(\" hsy=\");",
            "print(\" hya=\");",
            "print(\" hes=\");",
            "print(\" hrq=\");",
            "print(\" hbd=\");",
            "print(\" hsg=\");",
            "print(\" hak=\");",
            "print(\" hfa=\");",
            "print(\" hcl=\");",
            "print(\" hux=\");",
            "print(\" hrs=\");",
            "print(\" hcb=\");",
            "print(\" hdp=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
    }

    /// The :7 peer is byte-untouched -- its census fields, SYN
    /// arm, and state walk are the w23 lane's pins' needles and
    /// must all still be present.
    #[test]
    fn w23_peer_is_unchanged() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W23_SVC_PORT: u16 = 7;",
            "flags & W23_SYN != 0 && flags & W23_ACK == 0 && self.tcp_st <= 1",
            "self.tcp_gnxt = seq.wrapping_add(1);",
            "self.tcp_wnxt = W23_ISN.wrapping_add(1);",
            "W23_PSH | W23_ACK",
            "self.tcp_st = 3;",
            "self.tcp_st = 4;",
            "self.tcp_cls += 1;",
            "[vmm_smoke] w23 tcp closed",
            "print(\" tsy=\");",
            "print(\" tdp=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        // RST arm still precedes the endpoint match (the corr
        // pin's ordering claim).
        let rst = leg.find("flags & W23_RST != 0").expect("RST arm gone");
        let ep = leg
            .find("sport == self.tcp_lport && gip == self.tcp_gip")
            .expect("endpoint match gone");
        assert!(rst < ep, "RST arm no longer precedes the endpoint match");
    }

    // ---- Guest evidence ------------------------------------------

    /// net-init drives the fetch: a second SOCK_STREAM socket,
    /// bounded connect to 10.0.2.2:80, the real request, the
    /// recv loop to EOF, the status/Content-Length parse, close,
    /// the /proc/net/tcp post-session view.
    #[test]
    fn guest_drives_http_fetch() {
        let netinit = read_anchor(NETINIT);
        for needle in [
            "GET /w24 HTTP/1.0\\r\\nHost: veridian\\r\\n\\r\\n",
            "dst.sin_port = htons(80);",
            "veridian-ldd guest: w24 connect ",
            "w24 send ",
            "recv_wait(hs, rb + total",
            "w24 rx total=",
            "memcmp(rb, \"HTTP/1.0 \", 9)",
            "\"Content-Length:\"",
            "body == (size_t)clen",
            "w24 status=%d ",
            "w24 rxd=%s",
            "w24 close ",
            "w24 tcpdump begin",
            "w24 done",
            "w19 netinit park",
        ] {
            assert!(netinit.contains(needle), "net-init missing {needle}");
        }
        // The w24 block sits between `w23 done` and park -- the
        // :7 session fully closed before the fetch. The request
        // literal is unique to the w24 block.
        let d23 = netinit.find("w23 done").expect("w23 done gone");
        let h24 = netinit
            .find("GET /w24 HTTP/1.0\\r\\nHost: veridian")
            .expect("w24 request gone");
        let park = netinit.find("w19 netinit park").expect("park gone");
        assert!(
            d23 < h24 && h24 < park,
            "w24 must run after the w23 close, before park"
        );
    }

    // ---- Canonical log evidence ----------------------------------

    /// The committed carrier log records every stage verbatim:
    /// the second SYN's tx bytes, the staged SYN-ACK (ISN
    /// 0x77241000 -- session 1's offset), the completing ACK's
    /// estab line, the 37-byte request observed and parsed, the
    /// three staged response segments, the peer's FIN|ACK, the
    /// guest's FIN and the confirmed close -- and the guest-side
    /// markers pairing each stage, including the parse verdict.
    /// The w23 session's own chain is in the same run, proving
    /// the regression live. Ordering asserted; the census ledger
    /// proves both session shapes.
    #[test]
    fn log_records_full_fetch() {
        let log = read_anchor(LOG);
        for needle in [
            "veridian-ldd guest: w24 connect pr=1 err=0",
            "[vmm_smoke] w24 http syn seg=0x",
            "[vmm_smoke] w24 http syn sport=",
            "[vmm_smoke] w24 http synack seq=0x77241000",
            "[vmm_smoke] w24 http estab seq=",
            "veridian-ldd guest: w24 send rc=37",
            "[vmm_smoke] w24 http req n=37",
            "[vmm_smoke] w24 http req path=ok",
            "[vmm_smoke] w24 http seg seq=",
            "[vmm_smoke] w24 http finack staged",
            "veridian-ldd guest: w24 rx total=",
            "eof=1",
            "veridian-ldd guest: w24 status=200",
            "ok=1",
            "veridian-ldd guest: w24 rxd=",
            "veridian-ldd guest: w24 close rc=0",
            "veridian-ldd guest: w24 tcpdump begin",
            "veridian-ldd guest: w24 done",
            "[vmm_smoke] w24 http closed",
            // w23 regression in the same run:
            "[vmm_smoke] w23 tcp synack seq=0x77230000",
            "[vmm_smoke] w23 tcp closed",
            "veridian-ldd guest: w23 done",
            "w15net done:",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "canonical log missing {needle}");
        }
        // ordering: the fetch's stages in sequence.
        let at = |n: &str| -> usize { log.find(n).unwrap_or_else(|| panic!("log missing {n}")) };
        let syn = at("[vmm_smoke] w24 http syn seg=");
        let sya = at("[vmm_smoke] w24 http synack seq=");
        let est = at("[vmm_smoke] w24 http estab seq=");
        let req = at("[vmm_smoke] w24 http req n=37");
        let seg = at("[vmm_smoke] w24 http seg seq=");
        let fna = at("[vmm_smoke] w24 http finack staged");
        let cls = at("[vmm_smoke] w24 http closed");
        assert!(syn < sya, "SYN-ACK must follow the guest's SYN");
        assert!(sya < est, "estab must follow the staged SYN-ACK");
        assert!(est < req, "the request must follow the handshake");
        assert!(req < seg, "the response must follow the request");
        assert!(seg < fna, "the FIN|ACK follows the staged body");
        assert!(fna < cls, "the close confirms after FIN|ACK");
        // the census ledger -- both sessions' clean shapes.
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
        assert_eq!(field("hcn="), 1, "one :80 session served");
        assert!(field("hsy=") >= 1, "a SYN was observed");
        assert_eq!(field("hya="), field("hsy="), "every SYN answered");
        assert_eq!(field("hes="), 1, "exactly one handshake");
        assert_eq!(field("hrq="), 1, "one request segment observed");
        assert_eq!(field("hbd="), 0, "the request was GET /w24");
        assert_eq!(field("hsg="), 3, "headers + two body segments");
        assert_eq!(field("hfa="), 1, "one FIN|ACK staged");
        assert_eq!(field("hcl="), 1, "the close confirmed");
        assert_eq!(field("hrs="), 0, "no guest RST -- clean walk");
        assert_eq!(field("hcb="), 0, "no bad checksums");
        assert_eq!(field("hux="), 0, "no unexpected segments");
        // the :7 session's ledger stays clean in the same run.
        assert_eq!(field("tes="), 1, "w23: exactly one handshake");
        assert_eq!(field("tcl="), 1, "w23: the close confirmed");
        assert_eq!(field("trs="), 0, "w23: no guest RST");
        assert_eq!(field("tcb="), 0, "w23: no bad checksums");
        assert_eq!(field("tux="), 0, "w23: no unexpected segments");
    }

    /// The served body arrives byte-identical: `w24 rxd=` decodes
    /// to `W24_BODY` and the guest's `body=` count equals the
    /// wire's emitted Content-Length.
    #[test]
    fn log_body_is_verbatim() {
        let log = read_anchor(LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w24 rxd="))
            .expect("rxd line missing");
        let hex = line.split("w24 rxd=").nth(1).unwrap().trim();
        // decode hex -> bytes.
        let mut bytes = Vec::new();
        let hb = hex.as_bytes();
        let mut i = 0;
        while i + 1 < hb.len() {
            let hi = (hb[i] as char).to_digit(16).unwrap();
            let lo = (hb[i + 1] as char).to_digit(16).unwrap();
            bytes.push(((hi << 4) | lo) as u8);
            i += 2;
        }
        assert_eq!(
            bytes, b"veridian w24 http fetch body -- wire-served\n",
            "the served body is not verbatim"
        );
        // The guest's parse verdict is printed once with ok=1.
        assert!(
            log.contains("w24 status=200 clen=44 body=44 eof=1 ok=1"),
            "the guest's parse verdict is not the clean fetch"
        );
    }

    /// While the guest tick is absent the canonical carrier
    /// cannot reach the exchange -- the run instead carries the
    /// tick-block verbatim: init's yield-spin wait survives the
    /// 90 s deadline and reports the honest miss, the probe
    /// census stays frozen at reset + bare ACKNOWLEDGE (DRIVER
    /// never written), and the teardown is
    /// clean. The two discrimination carriers sit beside it:
    /// the unmodified tip base and w23's own source tree, both
    /// reproducing the identical stall (env-vs-code ruled out).
    #[test]
    fn log_records_the_tick_block() {
        let log = read_anchor(LOG);
        for needle in [
            "veridian-ldd guest: w19 diag net=lo",
            "veridian-ldd guest: w19 netinit fail ifindex tries=",
            "io=3,2 dfeat=0 acc=0 st=5 dok=0",
            "pit_edges=0 rtc_fires=0",
            "io_dlv=0",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "tick-block log missing {needle}");
        }
        for path in [
            "kernel/logs/w24-http-fetch/stall-tip-567084fe9.log",
            "kernel/logs/w24-http-fetch/stall-w23tree-f12a298fc.log",
        ] {
            let stall = read_anchor(path);
            for needle in ["net=lo", "dok=0"] {
                assert!(stall.contains(needle), "{path} missing {needle}");
            }
        }
    }

    // ---- Docs + bookkeeping --------------------------------------

    /// The lane doc names the mechanism + the synthesized-vs-real
    /// attribution + the second-connection choice verbatim.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "SYNTHESIZED",
            "10.0.2.2",
            "W24_HTTP_PORT",
            "bounded SECOND tracked connection",
            "Content-Length",
            "HTTP/1.0 200",
            "server-initiated",
            "hcb",
            "hsy",
            "hcl",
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
            tracker.contains("| w24-http-fetch |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w24_http_fetch\"",
            "\"| w24-http-fetch |\"",
            "pub mod r_w24_http_fetch;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w24-http-fetch", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w24-http-fetch/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_w24_http_fetch;"));
        assert!(successor_admits("| w24-http-fetch |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(LANE_DOC).is_ascii(), "lane doc US-ASCII");
        assert!(read_anchor(NETINIT).is_ascii(), "net-init US-ASCII");
    }
}
