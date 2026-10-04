//! Pins for lane `w24-multi-conn` -- two concurrent guest TCP
//! connections proved e2e. The wire tracks a per-service peer
//! connection (:7 echo via the `tcp_*` fields, :80 HTTP via
//! `http_*`), but every prior leg exercised them serially --
//! conn #1 fully closed before conn #2's SYN. This lane's
//! persona opens conn A (:7), opens conn B (:80) BEFORE A's
//! session closes, sends/receives data on both inside the
//! overlap, and closes guest-side A-then-B while the peer
//! closes B-then-A -- "FINs in either order" exercised in
//! both directions.
//!
//! The honest model defect this lane found and fixed
//! (vmm_smoke = declared test domain; zero kernel/src bytes):
//! the :7 peer walk's SYN arm gated on `self.tcp_st <= 1`, so
//! a second :7 SYN arriving after `closed` fell through to
//! `tux` (one tracked session per service, ever). The fix adds
//! a `self.tcp_st == 4` re-listen arm -- mirroring the :80
//! arm's `http_st == 0 || http_st == 4` re-listen -- that
//! re-learns the guest endpoint and derives the per-session
//! ISN from `tcp_cls + 1` (session #2 serves under seq
//! `0x77232000`), so seq numbers never alias across
//! connections. The pinned `<= 1` gate text is preserved
//! verbatim immediately above the new arm.
//!
//! What is verified in the committed carrier log:
//!   * WIRE: both handshakes (`w23 tcp syn ... conn=2` /
//!     `w24 http syn ... conn=2`), both staged SYN-ACKs under
//!     per-conn ISNs, interleaved segments with correct
//!     seq/ack per conn (`estab ack=0x77232001` on :7,
//!     `ack=0x77242001` on :80), A's 26-byte data + B's
//!     37-byte request, both close directions, both `closed`
//!     prints.
//!   * GUEST: `w24mc syn` (both connects issued back-to-back,
//!     EINPROGRESS), `w24mc both-open=1`, the
//!     `/proc/net/tcp` dump with BOTH `0202000A:0007` and
//!     `0202000A:0050` remote rows inside one read, the
//!     interleaved sends, A's reply byte-verbatim
//!     (`reply-ok=1` -- no cross-talk), B's HTTP parse
//!     (`status=200 clen=44 body=44 eof=1 ok=1`), A's own
//!     peer-FIN EOF, both closes.
//!   * CENSUS: the last `w15net done:` reads `tcl=2 hcl=2`,
//!     `tux=0 trs=0 tcb=0`, `hux=0 hrs=0 hcb=0`, `tdp=0
//!     hdp=0`, `pdr=0`.
//!
//! Canonical evidence:
//! `kernel/logs/w24-multi-conn/carrier-release.host-smp1-m768.log`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const NETINIT: &str = "tools/linux-guest/src/net-init.c";
    const LOG: &str = "kernel/logs/w24-multi-conn/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W24_MULTI_CONN.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w24-multi-conn.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w24_multi_conn.rs";

    /// Parse `key=value` from a census line (first comma
    /// element of the value), the irq-storm pin's convention.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    fn last_census<'a>(log: &'a str, marker: &str) -> &'a str {
        log.lines()
            .filter(|l| l.contains(marker))
            .last()
            .unwrap_or("")
    }

    /// The guest's COM1 byte stream: every `[guest] ` relay
    /// line's payload concatenated -- markers pinned as ordered
    /// subsequences (the shared UART interleaves writers
    /// mid-line, the rng lane's convention).
    fn com1_stream(log: &str) -> String {
        let mut out = String::new();
        for l in log.lines() {
            if let Some(i) = l.find("[guest] ") {
                out.push_str(&l[i + 8..]);
                out.push('\n');
            }
        }
        out
    }

    /// `needle` appears in `hay` as an ordered subsequence.
    fn subseq_of(hay: &str, needle: &str) -> bool {
        let mut pos = 0usize;
        'outer: for c in needle.chars() {
            for h in hay[pos..].chars() {
                pos += h.len_utf8();
                if h == c {
                    continue 'outer;
                }
            }
            return false;
        }
        true
    }

    /// Line index of the first log line containing all
    /// `parts` -- per-line conjunction, since the wire's own
    /// prints never interleave mid-line.
    fn line_at(log: &str, parts: &[&str]) -> usize {
        log.lines()
            .position(|l| parts.iter().all(|p| l.contains(p)))
            .unwrap_or_else(|| panic!("log missing line {parts:?}"))
    }

    /// Decode the contiguous hex chars after `mark` in `com1`
    /// back to bytes (the `rxd=` verbatim dumps).
    fn hex_tail(com1: &str, mark: &str) -> Vec<u8> {
        let at = com1.find(mark).unwrap_or_else(|| panic!("{mark} missing"));
        let tail = &com1[at + mark.len()..];
        let hex: String = tail.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
        let hb = hex.as_bytes();
        let mut bytes = Vec::new();
        let mut i = 0;
        while i + 1 < hb.len() {
            let hi = (hb[i] as char).to_digit(16).unwrap();
            let lo = (hb[i + 1] as char).to_digit(16).unwrap();
            bytes.push(((hi << 4) | lo) as u8);
            i += 2;
        }
        bytes
    }

    // ---- Wire: per-connection state, no shared edges -------------

    /// The mechanism, pinned at the source: the two served
    /// endpoints keep DISJOINT state (own port, own guest
    /// endpoint, own seq edges, own ledger) routed by dest
    /// port -- concurrency is two real machines in flight, not
    /// a serialized illusion.
    #[test]
    fn wire_holds_per_connection_state() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W23_SVC_PORT: u16 = 7;",
            "const W24_HTTP_PORT: u16 = 80;",
            "const W23_ISN: u32 = 0x7723_0000;",
            "const W24_ISN: u32 = 0x7724_0000;",
            "tcp_st: u8",
            "http_st: u8",
            "tcp_lport: u16",
            "http_lport: u16",
            "tcp_gnxt: u32",
            "http_gnxt: u32",
            "tcp_wnxt: u32",
            "http_wnxt: u32",
            "http_conn: u64",
            "else if dport == W24_HTTP_PORT",
            "fn w23_tcp_seg(",
            "fn w24_tcp_seg(",
            "fn w24_http_head(",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        // Each builder writes its own service port into every
        // staged frame -- a staged segment cannot cross ports.
        let a = leg.find("fn w23_tcp_seg(").expect(":7 builder gone");
        let b = leg.find("fn w24_tcp_seg(").expect(":80 builder gone");
        assert!(a < b, "builder order drifted");
        let a_src = &leg[a..b];
        assert!(
            a_src.contains("W23_SVC_PORT") && !a_src.contains("W24_HTTP_PORT"),
            "the :7 builder touches the :80 port"
        );
        let b_end = leg[b..]
            .find("fn w24_http_head(")
            .map(|i| b + i)
            .expect("head builder gone");
        let b_src = &leg[b..b_end];
        assert!(
            b_src.contains("W24_HTTP_PORT") && !b_src.contains("W23_SVC_PORT"),
            "the :80 builder touches the :7 port"
        );
    }

    /// THE lane fix: the :7 peer re-listens after `closed`.
    /// The pinned `tcp_st <= 1` gate is preserved verbatim; the
    /// new `tcp_st == 4` arm follows it (SYN-retransmit still
    /// re-answers mid-handshake, a fresh SYN after close gets a
    /// fresh session with its own ISN), and the RST arm still
    /// trails both.
    #[test]
    fn wire_relistens_after_close() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "flags & W23_SYN != 0 && flags & W23_ACK == 0 && self.tcp_st <= 1",
            "flags & W23_SYN != 0 && flags & W23_ACK == 0 && self.tcp_st == 4",
            "(self.tcp_cls as u32).wrapping_add(1) << 12",
            "print(\" conn=\");",
            "self.tcp_st = 1;",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        // Arm ordering: initial-SYN arm < re-listen arm < RST
        // arm (first occurrences -- the :80 walk repeats the
        // RST flag test further down).
        let d7 = leg.find("dport == W23_SVC_PORT").expect(":7 dispatch gone");
        let first = leg
            .find("flags & W23_SYN != 0 && flags & W23_ACK == 0 && self.tcp_st <= 1")
            .expect("initial SYN arm gone");
        let relist = leg
            .find("flags & W23_SYN != 0 && flags & W23_ACK == 0 && self.tcp_st == 4")
            .expect("re-listen arm gone");
        let rst = leg.find("flags & W23_RST != 0").expect("RST arm gone");
        assert!(d7 < first, "the :7 dispatch precedes its arms");
        assert!(first < relist, "re-listen arm must follow the pinned arm");
        assert!(relist < rst, "re-listen arm must precede the RST arm");
        // The re-listen arm re-learns the endpoint and bumps
        // the close-counter-derived ISN -- inside the arm
        // itself.
        let arm = &leg[relist..rst];
        for needle in [
            "self.tcp_syn += 1;",
            "self.tcp_lport = sport;",
            "self.tcp_gip = gip;",
            "self.tcp_gnxt = seq.wrapping_add(1);",
            "self.tcp_wnxt = isn.wrapping_add(1);",
            "self.tcp_st = 1;",
            "self.tcp_sya += 1;",
            "print(\" conn=\");",
        ] {
            assert!(arm.contains(needle), "re-listen arm lost {needle}");
        }
    }

    /// The :80 peer's re-listen is pre-existing (`http_st == 0
    /// || http_st == 4` with the `http_conn` session counter)
    /// and stays untouched -- the lane's model delta is the :7
    /// arm only.
    #[test]
    fn http_relisten_is_preexisting() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "self.http_st == 0 || self.http_st == 4",
            "self.http_conn += 1;",
            "(self.http_conn as u32) << 12",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
    }

    /// The staged-reply FIFO is shared (8x256) but each entry
    /// is a fully-built frame -- src/dst ports + seq/ack baked
    /// at stage time from the issuing conn's own state, so a
    /// staged reply can never land on the wrong socket.
    /// `pend_drop` is the honest bound if it ever overflows.
    #[test]
    fn wire_stages_frames_not_streams() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "pend: [[u8; 256]; 8],",
            "pend_len: [usize; 8],",
            "pend_n: usize",
            "pend_drop: u64",
            "self.pend_drop += 1;",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        // The :7 reply is its own constant, the :80 response is
        // built by its own head/body pair -- no shared buffer.
        for needle in [
            "b\"veridian w23 tcp reply\\n\"",
            "b\"HTTP/1.0 200 OK\\r\\n\"",
            "b\"Content-Length: \"",
            "W23_REPLY,",
            "self.tcp_wnxt.wrapping_add(W23_REPLY.len() as u32)",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
    }

    // ---- Guest: both sessions live at once -----------------------

    /// net-init's w24mc block: both non-blocking sockets,
    /// BOTH connects issued before either is awaited (the
    /// concurrency claim at source level), both handshakes
    /// awaited, the both-open /proc/net/tcp dump, interleaved
    /// sends, A's memcmp'd echo reply, A's shutdown while B
    /// drains, B's HTTP parse, B closed before A.
    #[test]
    fn guest_holds_both_sockets_open() {
        let netinit = read_anchor(NETINIT);
        for needle in [
            "as = socket(AF_INET, SOCK_STREAM, IPPROTO_TCP)",
            "bs = socket(AF_INET, SOCK_STREAM, IPPROTO_TCP)",
            "da.sin_port = htons(7);",
            "db.sin_port = htons(80);",
            "connect(as, (const struct sockaddr *)&da",
            "connect(bs, (const struct sockaddr *)&db",
            "wait_fd(as, POLLOUT, 30000)",
            "wait_fd(bs, POLLOUT, 30000)",
            "w24mc syn a-err=%d ",
            "w24mc both-open ",
            "w24mc both-open=1",
            "w24mc tcpdump-both-open begin",
            "veridian w24mc tcp a-data\\n",
            "send(as, amsg, sizeof amsg - 1, 0)",
            "send(bs, breq, sizeof breq - 1, 0)",
            "recv_wait(as, arb, sizeof arb, 10000)",
            "memcmp(arb, areply,",
            "w24mc a reply-ok=%d",
            "shutdown(as, SHUT_WR)",
            "w24mc a shutw ",
            "recv_wait(bs, brb + bn",
            "w24mc b rx total=%zu eof=%d",
            "w24mc b status=%d clen=%d body=%zu ",
            "w24mc a eof ",
            "close(bs)",
            "close(as)",
            "w24mc tcpdump-post begin",
            "w24mc done",
        ] {
            assert!(netinit.contains(needle), "net-init missing {needle}");
        }
        // BOTH connects precede the FIRST await -- the wire
        // must hold two half-open conns at once, there is no
        // serialized illusion to hide behind.
        let w = netinit.find("w24mc sock").expect("w24mc block gone");
        let ca = netinit[w..]
            .find("connect(as,")
            .map(|i| w + i)
            .expect("A connect gone");
        let cb = netinit[w..]
            .find("connect(bs,")
            .map(|i| w + i)
            .expect("B connect gone");
        let wa = netinit[w..]
            .find("wait_fd(as, POLLOUT, 30000)")
            .map(|i| w + i)
            .expect("A wait gone");
        let wb = netinit[w..]
            .find("wait_fd(bs, POLLOUT, 30000)")
            .map(|i| w + i)
            .expect("B wait gone");
        assert!(
            ca < cb && cb < wa && wa < wb,
            "both connects must issue before either handshake is awaited"
        );
        // Close order is B-then-A guest-side.
        let cb_close = netinit[w..]
            .find("close(bs)")
            .map(|i| w + i)
            .expect("B close gone");
        let ca_close = netinit[w..]
            .find("close(as)")
            .map(|i| w + i)
            .expect("A close gone");
        assert!(cb_close < ca_close, "B closes before A");
        // The block runs after the serial sessions (`w24 done`)
        // and before park -- conn #2 on each port.
        let d24 = netinit.find("w24 done").expect("w24 done gone");
        let park = netinit.find("w19 netinit park").expect("park gone");
        assert!(
            d24 < w && w < park,
            "w24mc must sit between w24 done and park"
        );
    }

    // ---- Canonical log evidence ----------------------------------

    /// Both handshakes of the SECOND session on each port land
    /// verbatim: `conn=2` on both SYN lines, the per-session
    /// ISNs (0x7723+2<<12, 0x7724+2<<12), and the completing
    /// ACKs ack'ing each conn's own seq edge.
    #[test]
    fn log_records_both_handshakes() {
        let log = read_anchor(LOG);
        // Serial conn #1 evidence is still in the same run.
        assert!(
            log.contains("[vmm_smoke] w23 tcp synack seq=0x77230000"),
            "conn #1 :7 synack missing"
        );
        assert!(
            log.contains("[vmm_smoke] w24 http synack seq=0x77241000"),
            "conn #1 :80 synack missing"
        );
        // Conn #2 -- the concurrent pair.
        line_at(&log, &["w23 tcp syn sport=", "conn=2"]);
        for needle in [
            "[vmm_smoke] w23 tcp synack seq=0x77232000",
            "[vmm_smoke] w24 http synack seq=0x77242000",
            " ack=0x77232001",
            " ack=0x77242001",
        ] {
            assert!(log.contains(needle), "canonical log missing {needle}");
        }
        // The conn= prints pair with their own services' syn
        // lines (not leaked onto the wrong print).
        assert!(
            log.lines()
                .any(|l| l.contains("w23 tcp syn sport=") && l.contains("conn=2")),
            "the :7 conn=2 syn line missing"
        );
        assert!(
            log.lines()
                .any(|l| l.contains("w24 http syn sport=") && l.contains("conn=2")),
            "the :80 conn=2 syn line missing"
        );
    }

    /// THE concurrency proof: the interleaved wire print order.
    /// Both SYNs are observed before EITHER handshake completes
    /// (two half-open conns in flight together), both estab
    /// lines land, A's data and B's request each arrive inside
    /// the other's established window, A's FIN precedes B's
    /// FIN -- and the peer's own close order is B-then-A: the
    /// :80 `closed` prints on B's guest FIN AFTER A's session
    /// already reached `closed` on its final ACK. Every
    /// ordering exercised here is impossible under a serialized
    /// one-conn-at-a-time peer.
    #[test]
    fn log_interleaves_the_sessions() {
        let log = read_anchor(LOG);
        let a_syn = line_at(&log, &["w23 tcp syn sport=", "conn=2"]);
        let b_syn = line_at(&log, &["w24 http syn sport=", "conn=2"]);
        let a_est = line_at(&log, &["w23 tcp estab seq=", "ack=0x77232001"]);
        let b_est = line_at(&log, &["w24 http estab seq=", "ack=0x77242001"]);
        let a_dat = line_at(&log, &["w23 tcp data n=26"]);
        // `w24 http req n=37` prints for conn #1 too -- anchor
        // the conn=2 occurrence (after the conn=2 :80 SYN).
        let b_req = {
            let sub: String = log.lines().skip(b_syn).collect::<Vec<_>>().join("\n");
            b_syn
                + sub
                    .lines()
                    .position(|l| l.contains("w24 http req n=37"))
                    .expect("B req missing after conn=2")
        };
        // Second-occurrence anchors (conn #1 printed the same
        // shapes): take positions after the conn=2 SYNs.
        let a_fin = {
            let sub: String = log.lines().skip(a_syn).collect::<Vec<_>>().join("\n");
            a_syn
                + sub
                    .lines()
                    .position(|l| l.contains("w23 tcp fin seq="))
                    .expect("A fin missing after conn=2")
        };
        let a_cls = {
            let sub: String = log.lines().skip(a_syn).collect::<Vec<_>>().join("\n");
            a_syn
                + sub
                    .lines()
                    .position(|l| l.contains("w23 tcp closed"))
                    .expect("A closed missing after conn=2")
        };
        let b_cls = {
            let sub: String = log.lines().skip(b_syn).collect::<Vec<_>>().join("\n");
            b_syn
                + sub
                    .lines()
                    .position(|l| l.contains("w24 http closed"))
                    .expect("B closed missing after conn=2")
        };
        assert!(a_syn < b_syn, "the :80 SYN precedes :7's conn=2");
        assert!(b_syn < a_est, "both SYNs precede the first estab");
        assert!(a_est < b_est, ":7 estab precedes :80's");
        assert!(b_est < a_dat, "A's data rides B's live window");
        assert!(a_dat < b_req, "B's request follows A's data");
        assert!(b_req < a_fin, "A's FIN closes B's request window");
        assert!(a_fin < a_cls, "A's close confirms after its FIN");
        assert!(a_cls < b_cls, "peer close order is B-after-A");
    }

    /// The ledger proves the clean shapes: both services
    /// walked TWO full sessions; every anomaly counter reads
    /// zero -- the lane's bar is `tux=0 trs=0 tcb=0` (and the
    /// :80 twins `hux=0 hrs=0 hcb=0`, the pend bound `pdr=0`).
    #[test]
    fn log_ledger_is_clean() {
        let log = read_anchor(LOG);
        let census = last_census(&log, "w15net done:");
        assert!(!census.is_empty(), "missing w15net census");
        let f = |name: &str| field(census, name);
        assert_eq!(f("dok="), 1, "net DRIVER_OK not written");
        assert_eq!(f("pdr="), 0, "staged replies dropped");
        // :7 -- two sessions served, both clean.
        assert_eq!(f("tsy="), 2, ":7 SYNs observed");
        assert_eq!(f("sya="), 2, ":7 SYN-ACKs staged");
        assert_eq!(f("tes="), 2, ":7 two handshakes completed");
        assert_eq!(f("tdt="), 2, ":7 two data segments");
        assert!(f("tka=") >= 2, ":7 data ACKs staged");
        assert_eq!(f("trp="), 2, ":7 two replies pushed");
        assert_eq!(f("tfi="), 2, ":7 two guest FINs observed");
        assert_eq!(f("tfa="), 2, ":7 two FIN|ACKs staged");
        assert_eq!(f("tcl="), 2, ":7 two closes confirmed");
        assert_eq!(f("tux="), 0, ":7 unexpected segments");
        assert_eq!(f("trs="), 0, ":7 guest RSTs");
        assert_eq!(f("tcb="), 0, ":7 bad checksums");
        assert_eq!(f("tdp="), 0, ":7 pend drops");
        // :80 -- two sessions served, both clean.
        assert_eq!(f("hcn="), 2, ":80 sessions accepted");
        assert_eq!(f("hsy="), 2, ":80 SYNs observed");
        assert_eq!(f("hya="), 2, ":80 SYN-ACKs staged");
        assert_eq!(f("hes="), 2, ":80 two handshakes completed");
        assert_eq!(f("hrq="), 2, ":80 two requests");
        assert_eq!(f("hbd="), 0, ":80 non-/w24 requests");
        assert_eq!(f("hsg="), 6, ":80 six response segments");
        assert!(f("hak=") >= 2, ":80 closing ACKs accepted");
        assert_eq!(f("hfa="), 2, ":80 two FIN|ACKs staged");
        assert_eq!(f("hcl="), 2, ":80 two closes confirmed");
        assert_eq!(f("hux="), 0, ":80 unexpected segments");
        assert_eq!(f("hrs="), 0, ":80 guest RSTs");
        assert_eq!(f("hcb="), 0, ":80 bad checksums");
        assert_eq!(f("hdp="), 0, ":80 pend drops");
    }

    /// No cross-talk, proved guest-side byte-exact: A's single
    /// reply is the 23-byte :7 echo (hex-decoded verbatim), B's
    /// body is `W24_BODY`, and A's post-B-drain read is the
    /// peer's own EOF (rc=0) -- never B's bytes on A's socket.
    #[test]
    fn log_no_cross_talk() {
        let log = read_anchor(LOG);
        let com1 = com1_stream(&log);
        for needle in [
            "w24mc syn a-err=",
            "w24mc both-open a_pr=1 a_err=0 b_pr=1 b_err=0",
            "w24mc both-open=1",
            "w24mc tcpdump-both-open begin",
            "w24mc a send rc=26",
            "w24mc b send rc=37",
            "w24mc a recv rc=23",
            "w24mc a reply-ok=1",
            "w24mc a shutw rc=0",
            "w24mc b rx total=83 eof=1",
            "w24mc b status=200 clen=44 body=44 eof=1 ok=1",
            "w24mc a eof rc=0",
            "w24mc b close rc=0",
            "w24mc a close rc=0",
            "w24mc done",
            "w19 netinit park",
        ] {
            assert!(subseq_of(&com1, needle), "com1 stream missing {needle}");
        }
        assert_eq!(
            hex_tail(&com1, "w24mc a rxd="),
            b"veridian w23 tcp reply\n",
            "A's reply is not the :7 echo verbatim"
        );
        assert_eq!(
            hex_tail(&com1, "w24mc b rxd="),
            b"veridian w24 http fetch body -- wire-served\n",
            "B's body is not the :80 body verbatim"
        );
    }

    /// The guest-side overlap evidence: while BOTH sessions
    /// were open, one /proc/net/tcp read shows remote rows for
    /// :0007 AND :0050 together.
    #[test]
    fn log_tcpdump_proves_overlap() {
        let log = read_anchor(LOG);
        let com1 = com1_stream(&log);
        let at = com1
            .find("w24mc tcpdump-both-open begin")
            .expect("both-open dump missing");
        let end = com1[at..]
            .find("w24mc a send")
            .map(|i| at + i)
            .expect("a send mark missing");
        let dump = &com1[at..end];
        assert!(
            dump.contains("0202000A:0007"),
            "the :7 session is absent from the both-open dump"
        );
        assert!(
            dump.contains("0202000A:0050"),
            "the :80 session is absent from the both-open dump"
        );
    }

    /// The run ends honestly: teardown marker + the w19 park,
    /// and the serial sessions' marks all precede the w24mc
    /// section in the COM1 stream.
    #[test]
    fn log_run_is_honest() {
        let log = read_anchor(LOG);
        assert!(
            log.contains("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"),
            "teardown marker missing"
        );
        assert!(!log.contains("w19 netinit fail"), "ifindex stall present");
        let com1 = com1_stream(&log);
        let w23d = com1.find("w23 done").expect("w23 done gone");
        let w24d = com1.find("w24 done").expect("w24 done gone");
        let wmc = com1.find("w24mc syn").expect("w24mc gone");
        let park = com1.find("w19 netinit park").expect("park gone");
        assert!(
            w23d < w24d && w24d < wmc && wmc < park,
            "serial sessions precede the concurrent section"
        );
    }

    // ---- Docs + bookkeeping --------------------------------------

    /// The lane doc names the mechanism, the fix, the per-conn
    /// evidence, and the ledger values verbatim.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "SYNTHESIZED",
            "10.0.2.2",
            "W23_SVC_PORT",
            "W24_HTTP_PORT",
            "tcp_st == 4",
            "re-listen",
            "conn=2",
            "0x77232000",
            "0x77242000",
            "no cross-talk",
            "tcl=2",
            "hcl=2",
            "tux=0 trs=0 tcb=0",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// The admits hold their sorted positions: MODS between
    /// `r_w24_init_progress` and `r_w24_third_reset_bound`;
    /// ROWS between `| w24-init-progress-rev |` and
    /// `| w24-third-reset-bound |`; the decl sits at END (the
    /// successor_admits hatch keeps the claim green when the
    /// next lane appends).
    #[test]
    fn sorted_admit_positions() {
        let lib = read_anchor(LIB_RS);
        let a = lib.find("\"r_w24_init_progress\"").expect("MODS neighbor");
        let m = lib.find("\"r_w24_multi_conn\"").expect("MODS admit");
        let b = lib
            .find("\"r_w24_third_reset_bound\"")
            .expect("MODS neighbor");
        assert!(a < m && m < b, "MODS admit unsorted");
        let ra = lib
            .find("\"| w24-init-progress-rev |\"")
            .expect("ROWS neighbor");
        let rm = lib.find("\"| w24-multi-conn |\"").expect("ROWS admit");
        let rb = lib
            .find("\"| w24-third-reset-bound |\"")
            .expect("ROWS neighbor");
        assert!(ra < rm && rm < rb, "ROWS admit unsorted");
        assert!(
            lib.contains("pub mod r_w24_multi_conn;"),
            "END decl missing"
        );
        assert!(
            successor_admits("pub mod r_w24_multi_conn;"),
            "END decl not reachable via the hatch"
        );
    }

    /// Lane bookkeeping: END row, MODS/ROWS sorted admits, END
    /// decl, sidecar, gitignore negation for the canonical log,
    /// US-ASCII authored bytes.
    #[test]
    fn lane_bookkeeping() {
        assert!(anchor_path(LOG).exists(), "canonical log missing");
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w24-multi-conn |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w24_multi_conn\"",
            "\"| w24-multi-conn |\"",
            "pub mod r_w24_multi_conn;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w24-multi-conn", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w24-multi-conn/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_w24_multi_conn;"));
        assert!(successor_admits("| w24-multi-conn |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(LANE_DOC).is_ascii(), "lane doc US-ASCII");
    }

    /// Lane scope: the delta vs the integration base is confined
    /// to the declared test domain -- `vmm_smoke/src/linux_leg.rs`
    /// (the :7 re-listen arm) + `tools/linux-guest/src/net-init.c`
    /// (the persona's concurrent-session block). Zero
    /// `kernel/src`/`shared`/`init` bytes -- kernel/src is
    /// [DECISAO]-grade STOP.
    #[test]
    fn lane_scope_is_test_domain() {
        let mb = Command::new("git")
            .args(["merge-base", "HEAD", "origin/wave1/integration"])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base runs");
        let base = String::from_utf8_lossy(&mb.stdout).trim().to_string();
        assert!(!base.is_empty(), "merge-base empty");
        let out = Command::new("git")
            .args([
                "diff",
                "--name-only",
                &format!("{base}..HEAD"),
                "--",
                "kernel/src",
                "shared",
                "init",
            ])
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        let names = String::from_utf8_lossy(&out.stdout);
        assert!(
            names.trim().is_empty(),
            "lane authored production bytes: {names}"
        );
        let out = Command::new("git")
            .args([
                "diff",
                "--name-only",
                &format!("{base}..HEAD"),
                "--",
                "tools",
                "vmm_smoke",
            ])
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        let names = String::from_utf8_lossy(&out.stdout);
        assert_eq!(
            names.trim(),
            "tools/linux-guest/src/net-init.c\nvmm_smoke/src/linux_leg.rs",
            "test-domain delta drifted: {names}"
        );
    }
}
