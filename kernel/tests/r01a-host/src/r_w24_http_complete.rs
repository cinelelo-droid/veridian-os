//! Pins for lane `w24-http-complete` -- the e2e completion of
//! `w24-http-fetch` now that `w24-guest-tick` landed (merged
//! `f0dd1563e`): the guest has real jiffies through the
//! faithful LAPIC TSC-deadline comparator, so the
//! never-had-jiffies bound that froze the impl lane's virtio
//! probe at `st=5`/`dok=0` is dead. This lane re-ran the w24
//! carrier on the merged tip and pins the FIXED state: the
//! net function's negotiation completes (`dok=1`), the :7
//! session and the :80 HTTP fetch both walk end-to-end, and
//! both per-service ledgers read the clean shapes.
//!
//! What is verified in merged truth (no code changed by this
//! lane):
//!   * WIRE (vmm_smoke, test-domain): the :80 peer machine in
//!     `end_tx_frame` -- own endpoint (`http_lport`/`http_gip`),
//!     own seq edges (`http_gnxt`/`http_wnxt`), own ledger --
//!     with the corr `F-W24HF-REV-7` fix present: the syn_rcvd
//!     arm is a plain `if self.http_st == 1`, followed by a
//!     standalone `if self.http_st == 2` (NOT `else if`), so a
//!     FIN or payload riding the completing ACK is consumed by
//!     the serving arms in the same pass.
//!   * TICK: `consumer.rs`'s `guest_tsc()` (the real `_rdtsc`
//!     comparator), `tsc_deadline` armed verbatim from the
//!     guest's MSR write, `tsc_fires` counted on delivery, and
//!     the leg's `fires=`/`apolls=` census fields.
//!   * GUEST (net-init, initramfs): after `w23 done`, the
//!     bounded non-blocking connect to 10.0.2.2:80
//!     (`wait_fd(hs, POLLOUT, 30000)` -- now actually able to
//!     return under real jiffies), the 37-byte `GET /w24`, the
//!     recv loop to the wire's FIN, the status/Content-Length
//!     parse, close, and park.
//!   * CENSUS: `w15net done:` carries the :80 ledger
//!     `hcn..hdp` after the :7 ledger `tsy..tdp`; a clean fetch
//!     reads `hcn=1 hsy>=1 hya=hsy hes=1 hrq=1 hbd=0 hsg=3
//!     hfa=1 hcl=1 hux=0 hrs=0 hcb=0`.
//!
//! Canonical evidence:
//! `kernel/logs/w24-http-complete/carrier-release.host-smp1-m768.log`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const NETINIT: &str = "tools/linux-guest/src/net-init.c";
    const LOG: &str = "kernel/logs/w24-http-complete/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W24_HTTP_COMPLETE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w24-http-complete.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w24_http_complete.rs";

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

    /// F-W24HF-REV-7 FIXED in merged truth: the :80 syn_rcvd arm
    /// is no longer `else if`-bound to the serving walk -- a
    /// segment that just completed the handshake flows through
    /// the st==2 arms in the same pass, so a FIN (or payload)
    /// riding the completing ACK is consumed there; one ack
    /// edge covers data+FIN together.
    #[test]
    fn wire_fin_on_completing_ack_is_consumed() {
        let leg = read_anchor(LEG_RS);
        assert!(
            !leg.contains("else if self.http_st == 2"),
            "the :80 serving walk is else-if bound again"
        );
        for needle in [
            "// Not `else if`: a segment that",
            "if self.http_st == 2 {",
            ".wrapping_add(u32::from(",
            "flags & W23_FIN != 0,",
            "F-W24HF-REV-7",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        // ordering inside the :80 walk: the completing-ACK arm
        // precedes the standalone st==2 walk.
        let http = leg
            .find("dport == W24_HTTP_PORT")
            .expect(":80 dispatch gone");
        let st1 = leg[http..]
            .find("if self.http_st == 1 {")
            .map(|i| http + i)
            .expect(":80 syn_rcvd arm gone");
        let st2 = leg[http..]
            .find("if self.http_st == 2 {")
            .map(|i| http + i)
            .expect(":80 serving arm gone");
        assert!(st1 < st2, "the serving walk must follow the syn_rcvd arm");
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

    /// The :7 peer is byte-untouched by this lane -- its census
    /// fields, SYN arm, and state walk are the w23 lane's pins'
    /// needles and must all still be present. (The :7 walk keeps
    /// its own pre-existing `else if self.tcp_st == 2` shape --
    /// the same latent F-7-class corner the w24 review named on
    /// :80; unexercised by this session's standalone-FIN close,
    /// named in the lane doc, zero bytes changed here.)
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

    // ---- Tick: the dead bound's machinery ------------------------

    /// The bound that PARTIALed the impl lane is dead in merged
    /// truth: the consumer's comparator reads the guest's real
    /// TSC, the arm stores the deadline verbatim, fires count,
    /// and the leg exposes armed-park polls + prints `fires=`/
    /// `apolls=` on the `w23 done:` census.
    #[test]
    fn tick_is_real_in_merged_truth() {
        let consumer = read_anchor(CONSUMER_RS);
        for needle in [
            "pub fn guest_tsc() -> u64",
            "core::arch::x86_64::_rdtsc()",
            "tsc_deadline",
            ">= self.tsc_deadline",
            "tsc_fires += 1",
            "pub fn deadline_armed(",
            "pub fn tsc_fires(",
        ] {
            assert!(consumer.contains(needle), "consumer.rs lost {needle}");
        }
        let leg = read_anchor(LEG_RS);
        for needle in [
            "W24_DUE_GRACE_TSC",
            "W24_ARMED_PARK_TSC",
            "w24_apolls",
            "print(\" fires=\");",
            "print(\" apolls=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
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
            "wait_fd(hs, POLLOUT, 30000)",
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
            "[vmm_smoke] w24 http syn seg=0x",
            "[vmm_smoke] w24 http syn sport=",
            "[vmm_smoke] w24 http synack seq=0x77241000",
            "[vmm_smoke] w24 http estab seq=",
            "[vmm_smoke] w24 http req n=37",
            "[vmm_smoke] w24 http req path=ok",
            "[vmm_smoke] w24 http seg seq=",
            "[vmm_smoke] w24 http finack staged",
            "[vmm_smoke] w24 http closed",
            "eof=1",
            "ok=1",
            // w23 regression in the same run:
            "[vmm_smoke] w23 tcp synack seq=0x77230000",
            "[vmm_smoke] w23 tcp estab seq=",
            "[vmm_smoke] w23 tcp data n=22",
            "[vmm_smoke] w23 tcp closed",
            "w15net done:",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "canonical log missing {needle}");
        }
        // the guest's marks ride the shared-UART relay -- pin
        // them as ordered subsequences of the COM1 stream.
        let com1 = com1_stream(&log);
        for needle in [
            "veridian-ldd guest: w23 connect pr=1 err=0",
            "veridian-ldd guest: w23 send rc=22",
            "veridian-ldd guest: w23 close rc=0",
            "veridian-ldd guest: w23 done",
            "veridian-ldd guest: w24 connect pr=1 err=0",
            "veridian-ldd guest: w24 send rc=37",
            "veridian-ldd guest: w24 rx total=",
            "veridian-ldd guest: w24 status=200 clen=44 body=44 eof=1 ok=1",
            "veridian-ldd guest: w24 rxd=",
            "veridian-ldd guest: w24 close rc=0",
            "veridian-ldd guest: w24 tcpdump begin",
            "veridian-ldd guest: w24 done",
            "veridian-ldd guest: w19 netinit park",
        ] {
            assert!(subseq_of(&com1, needle), "com1 stream missing {needle}");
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
        let census = last_census(&log, "w15net done:");
        assert!(!census.is_empty(), "missing w15net census");
        let f = |name: &str| field(census, name);
        // the negotiation completed -- the impl lane's frozen
        // probe (st=5/dok=0) is gone.
        assert_eq!(f("dok="), 1, "net DRIVER_OK not written");
        assert!(f("fok=") >= 1, "no feature-ok read");
        assert!(f("qen=") >= 1, "no queue enable");
        // :80 -- the full fetch, exactly once.
        assert_eq!(f("hcn="), 1, "one :80 session served");
        assert!(f("hsy=") >= 1, "a SYN was observed");
        assert_eq!(f("hya="), f("hsy="), "every SYN answered");
        assert_eq!(f("hes="), 1, "exactly one handshake");
        assert_eq!(f("hrq="), 1, "one request segment observed");
        assert_eq!(f("hbd="), 0, "the request was GET /w24");
        assert_eq!(f("hsg="), 3, "headers + two body segments");
        assert_eq!(f("hfa="), 1, "one FIN|ACK staged");
        assert_eq!(f("hcl="), 1, "the close confirmed");
        assert_eq!(f("hrs="), 0, "no guest RST -- clean walk");
        assert_eq!(f("hcb="), 0, "no bad checksums");
        assert_eq!(f("hux="), 0, "no unexpected segments");
        // :7 -- the regression session stays clean in the same
        // run (send + staged reply + FIN both ways).
        assert!(f("tsy=") >= 1, "w23: a SYN was observed");
        assert_eq!(f("sya="), f("tsy="), "w23: every SYN answered");
        assert_eq!(f("tes="), 1, "w23: exactly one handshake");
        assert_eq!(f("tdt="), 1, "w23: one data segment observed");
        assert!(f("tka=") >= 1, "w23: an ACK was staged");
        assert!(f("trp=") >= 1, "w23: a reply was pushed");
        assert_eq!(f("tfi="), 1, "w23: the guest FIN observed");
        assert_eq!(f("tfa="), 1, "w23: one FIN|ACK staged");
        assert_eq!(f("tcl="), 1, "w23: the close confirmed");
        assert_eq!(f("trs="), 0, "w23: no guest RST");
        assert_eq!(f("tcb="), 0, "w23: no bad checksums");
        assert_eq!(f("tux="), 0, "w23: no unexpected segments");
    }

    /// The served body arrives byte-identical: `w24 rxd=` decodes
    /// to `W24_BODY` and the guest's `body=` count equals the
    /// wire's emitted Content-Length.
    #[test]
    fn log_body_is_verbatim() {
        let log = read_anchor(LOG);
        let com1 = com1_stream(&log);
        // locate the rxd payload in the COM1 stream (interleave-
        // safe): every hex char after `w24 rxd=` up to the
        // newline, contiguous in the relayed bytes.
        let at = com1.find("w24 rxd=").expect("rxd mark missing");
        let tail = &com1[at + 8..];
        let hex: String = tail.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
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
            subseq_of(&com1, "w24 status=200 clen=44 body=44 eof=1 ok=1"),
            "the guest's parse verdict is not the clean fetch"
        );
    }

    /// The bound is dead IN THE RUN, not just the source: the
    /// net function's negotiation reaches DRIVER_OK, the guest's
    /// ifindex wait reports success, no `w19 netinit fail`
    /// ifindex miss prints, the tick census carries real fires
    /// (every delivery src=due), and the parked run ends at its
    /// terminal marker with armed-park polls counted.
    #[test]
    fn log_tick_and_probe_are_live() {
        let log = read_anchor(LOG);
        assert!(
            !log.contains("w19 netinit fail"),
            "the ifindex stall signature is present"
        );
        // the frozen-probe signature is absent at the park-time
        // census (dok=1 asserted above; a transient mid-probe
        // census may legitimately show dok=0 earlier in a run).
        let net = last_census(&log, "w15net done:");
        assert!(
            !net.contains("st=5 dok=0"),
            "the frozen probe census is present at park"
        );
        let w23 = last_census(&log, "w23 done:");
        assert!(!w23.is_empty(), "w23 done census missing");
        assert_eq!(field(w23, "vec30="), 0, "vec30 fabrication returned");
        assert_eq!(field(w23, "io="), 0, "PIT ioapic deliveries present");
        assert_eq!(field(w23, "pic="), 0, "PIC deliveries present");
        let fires = field(w23, "fires=");
        assert!(fires >= 1, "no real TSC-deadline fires counted");
        let due = field(w23, "due=");
        let wake = field(w23, "wake=");
        assert!(due + wake >= fires, "fires {fires} > due+wake {due}+{wake}");
        let _ = field(w23, "apolls=");
        // the guest proved its interface is up before the
        // sessions ran: the ifindex resolved and IFF_UP set.
        let com1 = com1_stream(&log);
        for needle in [
            "veridian-ldd guest: w19 netinit if=eth0 idx=",
            "veridian-ldd guest: w19 netinit ifup",
        ] {
            assert!(subseq_of(&com1, needle), "com1 stream missing {needle}");
        }
    }

    // ---- Docs + bookkeeping --------------------------------------

    /// The lane doc names the mechanism + the completed
    /// exchange + the ledger values verbatim.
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
            "w24-guest-tick",
            "dok=1",
            "hcn=1",
            "hsg=3",
            "hcl=1",
            "F-W24HF-REV-7",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// The admits hold their sorted positions: the MODS member
    /// between `r_w23_tcp_handshake` and `r_w24_http_fetch`, the
    /// ROWS member between `| w23-tcp-handshake-rev |` and
    /// `| w24-http-fetch |`.
    #[test]
    fn sorted_admit_positions() {
        let lib = read_anchor(LIB_RS);
        let a = lib.find("\"r_w23_tcp_handshake\"").expect("MODS neighbor");
        let m = lib.find("\"r_w24_http_complete\"").expect("MODS admit");
        let b = lib.find("\"r_w24_http_fetch\"").expect("MODS neighbor");
        assert!(a < m && m < b, "MODS admit unsorted");
        let ra = lib
            .find("\"| w23-tcp-handshake-rev |\"")
            .expect("ROWS neighbor");
        let rm = lib.find("\"| w24-http-complete |\"").expect("ROWS admit");
        let rb = lib.find("\"| w24-http-fetch |\"").expect("ROWS neighbor");
        assert!(ra < rm && rm < rb, "ROWS admit unsorted");
        let d = lib.rfind("pub mod r_w24_http_complete;").expect("END decl");
        let tail = &lib[d..];
        assert!(
            tail.trim_end().ends_with("pub mod r_w24_http_complete;"),
            "END decl is not the last decl"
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
            tracker.contains("| w24-http-complete |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w24_http_complete\"",
            "\"| w24-http-complete |\"",
            "pub mod r_w24_http_complete;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w24-http-complete", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w24-http-complete/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_w24_http_complete;"));
        assert!(successor_admits("| w24-http-complete |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(LANE_DOC).is_ascii(), "lane doc US-ASCII");
    }

    /// Lane scope: the delta vs the integration base carries zero
    /// production bytes -- no `kernel/src`, `shared`, `init`,
    /// `tools`, or `vmm_smoke` changes. This lane is evidence +
    /// bookkeeping only (the corr fix for F-7 already merged on
    /// the base; kernel/src is [DECISAO]-grade STOP).
    #[test]
    fn lane_scope_is_evidence_only() {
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
                "tools",
                "vmm_smoke",
            ])
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        let names = String::from_utf8_lossy(&out.stdout);
        assert!(
            names.trim().is_empty(),
            "lane authored production bytes: {names}"
        );
    }
}
