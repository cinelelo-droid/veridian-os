//! Lane `rev-w24-dns-udp`: the hostile independent review of
//! `w24-dns-udp` (impl tip `a6af70dbf`, merged on
//! `wave1/integration` at `2a0ed7ed4` = the integration tip this
//! review cut from; impl's own base `d0041fc3b`). Verdict:
//! **SOUND** -- 0 critical / 0 major / 0 minor / 3 notes.
//! Review doc `docs/reviews/REVIEW-W24-DNS-UDP.md`; evidence
//! `kernel/logs/rev-w24-dns-udp/`.
//!
//! Green re-derivation pins cover the claims that held up
//! byte-exact against the committed carrier (sha256 +
//! 345,513 lines vs `.cmd.txt`/sidecar records). The guest's
//! query is decoded from the `qry=` hex (:292418) as a real RFC
//! 1035 message -- 29 bytes, ID 0x2407, RD, QD=1,
//! `w24dns.test`, QTYPE A QCLASS IN -- and matched to the
//! committed C array in `net-init.c`. The wire's response is
//! decoded from the `rrh=` hex (:297161) -- ID echoed, flags
//! 0x8580 (QR|AA|RD|RA, RCODE 0), QD echoed verbatim, answer
//! NAME 0xC00C ptr / TYPE A / CLASS IN / TTL 60 / 10.0.2.66 --
//! and recomposed byte-for-byte by a test-local port of
//! `w24_dns_pkt`. The UDP checksum fold is proven both
//! directions by a test-local `w24_udp_cksum` port: the emitted
//! datagram receiver-folds to 0, and the guest's query carries
//! a nonzero checksum so the wire's `csum != 0` accept path
//! really ran (zero `w24 dns ckbad` prints). The guest's parse
//! is a gate chain (ID echo + QR + RCODE-0 + ANCOUNT >= 1,
//! `dns_name_end` walks, TYPE/CLASS/RDLENGTH bounds) before
//! `ok=1` -- verification, not printing. Census is byte-exact:
//! dnq=1 dna=1 dno=0 dnb=0 dnk=0 serr=0 nrst=0 pdr=0.
//!
//! Three `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the impl surfaces:
//!
//! - `defect_n_w24dns_rev1_tracku_query_len` -- the TRACK-U
//!   `| w24-dns-udp |` row claims "the composed 33-byte query";
//!   the query is 29 bytes on every surface (the C array, the
//!   `len=29 rc=29` tx mark, the 58-hex `qry=` dump, the lane
//!   doc's own "29-byte" wording). FIXED: the row names the
//!   true 29-byte length.
//! - `defect_n_w24dns_rev2_qclass_bound` -- the arm's answer
//!   gate keys on `qtype == 1` alone; QCLASS is never parsed,
//!   so a QTYPE=A QCLASS!=IN question gets a response whose
//!   echoed question carries the non-IN class while its answer
//!   asserts CLASS IN. Latent, unnamed anywhere. FIXED
//!   (fix-agnostic): the lane doc names the class bound, or
//!   the arm requires QCLASS IN on the A-answer path.
//! - `defect_n_w24dns_rev3_end_decl_pair` -- the lib.rs
//!   END-decl block for `pub mod r_w24_dns_udp;` is truncated:
//!   the `// Decl at END -- every prior END-reaching reader
//!   carries the` lead is missing (`// successor_admits hatch.`
//!   dangles) and the `/* Re-aim (w24-dns-udp):` opener never
//!   gets its `// this lane's END decl */` closer. FIXED: the
//!   decl block carries the full convention pair.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w24_dns_udp.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const NET_RS: &str = "vmm_smoke/src/virtio/net.rs";
    const NETINIT: &str = "tools/linux-guest/src/net-init.c";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W24_DNS_UDP.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w24-dns-udp.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w24_dns_udp.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W24-DNS-UDP.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w24-dns-udp.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w24-dns-udp/carrier-release.host-smp1-m768.log";
    const CARRIER_CMD: &str = "kernel/logs/w24-dns-udp/carrier-release.host-smp1-m768.cmd.txt";
    const CARRIER_SHA: &str = "0f0e686f29b2879df789a084dd444fd1942452e792c9950fc68b3bcc6fb23dab";
    /// wave1/integration tip this review cut from.
    const MERGE_TIP: &str = "2a0ed7ed4d468977fd451c4f3531c22381f2b196";
    /// The impl lane's own base (branch point it cut from).
    const IMPL_BASE: &str = "d0041fc3bc2f693c22d51bb311be621330860f89";
    /// The impl lane tip.
    const IMPL_TIP: &str = "a6af70dbfd720aafb3ad3044ebbb6ca8e5409422";

    /// The query's wire bytes -- the committed C array's exact
    /// content, re-derived here so the pins decode the log's
    /// `qry=` hex against an independent composition, not the
    /// lane's own buffer.
    const QUERY: &[u8] = &[
        0x24, 0x07, 0x01, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x06, b'w', b'2',
        b'4', b'd', b'n', b's', 0x04, b't', b'e', b's', b't', 0x00, 0x00, 0x01, 0x00, 0x01,
    ];

    /// The response's DNS-message bytes the log's `rrh=` dump
    /// carries -- the parse target the in-test composer must
    /// reproduce.
    const RRH_HEX: &str = "24078580000100010000000006773234646e7304746573\
74740000010001c00c000100010000003c00040a000242";

    const GW_MAC: [u8; 6] = [0x52, 0x55, 0x0a, 0x00, 0x02, 0x02];
    const GW_IP: [u8; 4] = [0x0a, 0x00, 0x02, 0x02];
    const GUEST_MAC: [u8; 6] = [0x02, 0x76, 0x65, 0x72, 0x69, 0x64];
    const GUEST_IP: [u8; 4] = [0x0a, 0x00, 0x02, 0x0f];
    const DNS_PORT: u16 = 53;
    const GUEST_SPORT: u16 = 46028;
    const ANSWER_ADDR: [u8; 4] = [0x0a, 0x00, 0x02, 0x42];
    const ANSWER_TTL: u32 = 60;

    /// Last line containing `marker` (the run's final census).
    fn last_census<'a>(log: &'a str, marker: &str) -> &'a str {
        log.lines()
            .filter(|l| l.contains(marker))
            .last()
            .unwrap_or("")
    }

    /// Pull `key=` fields out of one census line and parse the
    /// value as u64.
    fn field(line: &str, name: &str) -> u64 {
        for tok in line.split_whitespace() {
            if let Some((k, v)) = tok.split_once('=') {
                if k == name.trim_end_matches('=') {
                    return v
                        .split(',')
                        .next()
                        .unwrap_or("0")
                        .parse::<u64>()
                        .unwrap_or(0);
                }
            }
        }
        0
    }

    /// Decode lowercase hex -> bytes.
    fn unhex(s: &str) -> Vec<u8> {
        let b = s.as_bytes();
        assert_eq!(b.len() % 2, 0, "odd hex");
        (0..b.len() / 2)
            .map(|i| {
                let h = |c: u8| -> u8 {
                    match c {
                        b'0'..=b'9' => c - b'0',
                        b'a'..=b'f' => c - b'a' + 10,
                        _ => panic!("bad hex {c}"),
                    }
                };
                (h(b[2 * i]) << 4) | h(b[2 * i + 1])
            })
            .collect()
    }

    /// Test-local port of the wire's `w21_cksum`: one's-complement
    /// sum of 16-bit big-endian words, odd tail byte padded.
    fn rev_cksum(b: &[u8]) -> u16 {
        let mut s = 0u32;
        let mut i = 0;
        while i + 1 < b.len() {
            s += u32::from(u16::from_be_bytes([b[i], b[i + 1]]));
            i += 2;
        }
        if i < b.len() {
            s += u32::from(b[i]) << 8;
        }
        s = (s >> 16) + (s & 0xffff);
        s += s >> 16;
        !(s as u16)
    }

    /// Test-local port of `w24_udp_cksum`: RFC 768 pseudo-header
    /// (src/dst, zero+proto 17, datagram length) folded with the
    /// datagram.
    fn rev_udp_cksum(sip: &[u8; 4], dip: &[u8; 4], dg: &[u8]) -> u16 {
        let mut ph = [0u8; 12];
        ph[0..4].copy_from_slice(sip);
        ph[4..8].copy_from_slice(dip);
        ph[9] = 17;
        let l = (dg.len() as u16).to_be_bytes();
        ph[10] = l[0];
        ph[11] = l[1];
        let mut s = u32::from(!rev_cksum(&ph)) + u32::from(!rev_cksum(dg));
        s = (s >> 16) + (s & 0xffff);
        s += s >> 16;
        !(s as u16)
    }

    /// Test-local port of `w24_dns_pkt`: compose the full
    /// eth+IPv4+UDP+DNS response frame for `(gmac, gip, lport,
    /// qmsg, qend, answer)`; returns the frame length.
    fn rev_dns_pkt(
        gmac: &[u8; 6],
        gip: &[u8; 4],
        lport: u16,
        qmsg: &[u8],
        qend: usize,
        answer: bool,
        out: &mut [u8; 256],
    ) -> usize {
        out[0..6].copy_from_slice(gmac);
        out[6..12].copy_from_slice(&GW_MAC);
        out[12] = 0x08;
        out[13] = 0x00;
        let mut msg = [0u8; 220];
        msg[0] = qmsg[0];
        msg[1] = qmsg[1];
        let mut flags = 0x8480u16; // QR | AA | RA
        if u16::from_be_bytes([qmsg[2], qmsg[3]]) & 0x0100 != 0 {
            flags |= 0x0100; // RD echoes
        }
        msg[2..4].copy_from_slice(&flags.to_be_bytes());
        msg[4..6].copy_from_slice(&1u16.to_be_bytes());
        msg[6..8].copy_from_slice(&u16::from(answer).to_be_bytes());
        let qsec = qend - 12;
        msg[12..12 + qsec].copy_from_slice(&qmsg[12..qend]);
        let mut mn = 12 + qsec;
        if answer {
            msg[mn] = 0xc0;
            msg[mn + 1] = 0x0c;
            msg[mn + 2..mn + 4].copy_from_slice(&1u16.to_be_bytes());
            msg[mn + 4..mn + 6].copy_from_slice(&1u16.to_be_bytes());
            msg[mn + 6..mn + 10].copy_from_slice(&ANSWER_TTL.to_be_bytes());
            msg[mn + 10..mn + 12].copy_from_slice(&4u16.to_be_bytes());
            msg[mn + 12..mn + 16].copy_from_slice(&ANSWER_ADDR);
            mn += 16;
        }
        let total = (20 + 8 + mn) as u16;
        out[14] = 0x45;
        out[15] = 0;
        out[16..18].copy_from_slice(&total.to_be_bytes());
        out[18] = 0;
        out[19] = 0;
        out[20] = 0x40;
        out[21] = 0;
        out[22] = 64;
        out[23] = 17;
        out[24] = 0;
        out[25] = 0;
        out[26..30].copy_from_slice(&GW_IP);
        out[30..34].copy_from_slice(gip);
        let cs = rev_cksum(&out[14..34]);
        out[24..26].copy_from_slice(&cs.to_be_bytes());
        let t = 34usize;
        let ulen = (8 + mn) as u16;
        out[t..t + 2].copy_from_slice(&DNS_PORT.to_be_bytes());
        out[t + 2..t + 4].copy_from_slice(&lport.to_be_bytes());
        out[t + 4..t + 6].copy_from_slice(&ulen.to_be_bytes());
        out[t + 6] = 0;
        out[t + 7] = 0;
        out[t + 8..t + 8 + mn].copy_from_slice(&msg[..mn]);
        let end = t + 8 + mn;
        let cs = rev_udp_cksum(&GW_IP, gip, &out[t..end]);
        out[t + 6..t + 8].copy_from_slice(&cs.to_be_bytes());
        end
    }

    /// `git show <rev>:<path>` -> file contents at that rev.
    fn git_show(rev: &str, path: &str) -> String {
        let out = Command::new("git")
            .args(["show", &format!("{rev}:{path}")])
            .current_dir(repo_root())
            .output()
            .expect("git show runs");
        assert!(out.status.success(), "git show {rev}:{path} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git diff --name-only <a> <b> -- <paths...>` -> names.
    fn diff_names(from: &str, to: &str, paths: &[&str]) -> Vec<String> {
        let mut args = vec!["diff", "--name-only", from, to, "--"];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff {from}..{to} failed");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|s| s.to_string())
            .collect()
    }

    /// `git log --first-parent --no-merges --name-only --format=
    /// <from>..HEAD` -> files touched by lane-authored non-merge
    /// commits only.
    fn lane_authored_names(from: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{from}..HEAD");
        let mut args = vec![
            "log",
            "--first-parent",
            "--no-merges",
            "--name-only",
            "--format=",
            range.as_str(),
            "--",
        ];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git log runs");
        assert!(out.status.success(), "git log {from}..HEAD failed");
        let mut names: Vec<String> = String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .collect();
        names.sort();
        names.dedup();
        names
    }

    /// `sha256sum <path>` of a committed file, recomputed live.
    fn live_sha256(rel: &str) -> String {
        let out = Command::new("sha256sum")
            .arg(rel)
            .current_dir(repo_root())
            .output()
            .expect("sha256sum runs");
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string()
    }

    /// `git merge-base --is-ancestor <a> <b>` -> exit status.
    fn is_ancestor(anc: &str, desc: &str) -> bool {
        Command::new("git")
            .args(["merge-base", "--is-ancestor", anc, desc])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base runs")
            .status
            .success()
    }

    // --- A. green re-derivation pins -----------------------

    /// Carrier identity: live sha256 + line count against the
    /// committed `.cmd.txt` and sidecar records; the run
    /// completed honestly (terminal marker observed + teardown
    /// census present).
    #[test]
    fn carrier_identity_verbatim() {
        let sha = live_sha256(CARRIER_LOG);
        assert_eq!(sha, CARRIER_SHA, "carrier sha drifted");
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(log.lines().count(), 345_513, "carrier line count drifted");
        let cmd = read_anchor(CARRIER_CMD);
        assert!(cmd.contains(&sha), ".cmd.txt lost canonical sha");
        assert!(
            cmd.contains("iter1_terminal_marker=observed"),
            ".cmd.txt lost terminal marker"
        );
        let side = read_anchor(LANE_SIDECAR);
        assert!(side.contains(&sha), "sidecar lost canonical sha");
        assert!(side.contains("345513"), "sidecar lost line count");
        assert!(side.contains("23254074"), "sidecar lost byte count");
    }

    /// The guest's query is a real RFC 1035 message: decode the
    /// log's `qry=` hex and assert every field, then match the
    /// bytes against the committed C array and the independent
    /// composition in this file.
    #[test]
    fn query_bytes_are_real_rfc1035() {
        let log = read_anchor(CARRIER_LOG);
        let qline = log
            .lines()
            .find(|l| l.contains("w24 dns qry="))
            .expect("qry= line present");
        let hex = qline
            .split("qry=")
            .nth(1)
            .unwrap()
            .split_whitespace()
            .next()
            .unwrap()
            .trim_end();
        let q = unhex(hex);
        assert_eq!(q.len(), 29, "query length drifted");
        assert_eq!(q, QUERY, "log query bytes != composed query");
        // RFC 1035 header: ID 0x2407, flags RD only, QD=1, rest 0.
        assert_eq!(&q[0..2], &[0x24, 0x07], "ID drifted");
        assert_eq!(&q[2..4], &[0x01, 0x00], "flags drifted (RD)");
        assert_eq!(&q[4..12], &[0, 1, 0, 0, 0, 0, 0, 0], "counts drifted");
        // QNAME: 06 "w24dns" 04 "test" 00; QTYPE A; QCLASS IN.
        assert_eq!(&q[12..25], b"\x06w24dns\x04test\x00", "QNAME drifted");
        assert_eq!(&q[25..29], &[0, 1, 0, 1], "QTYPE/QCLASS drifted");
        // The committed persona source carries the same array.
        let src = read_anchor(NETINIT);
        for needle in [
            "static const unsigned char qry[]",
            "0x24, 0x07",
            "0x01, 0x00",
            "0x00, 0x01",
            "0x06, 'w', '2', '4', 'd', 'n', 's'",
            "0x04, 't', 'e', 's', 't'",
            "socket(AF_INET, SOCK_DGRAM, 0)",
            "ns.sin_port = htons(53)",
            "htonl(0x0a000202)",
            "sendto(ds, qry, sizeof qry, 0,",
        ] {
            assert!(src.contains(needle), "persona source missing {needle}");
        }
        // The tx mark records the true length.
        assert!(
            log.contains("w24 dns tx name=w24dns.test id=0x2407 len=29 rc=29 errno=0"),
            "tx mark drifted"
        );
    }

    /// The wire's response is spec-valid DNS: decode the log's
    /// `rrh=` hex field by field, prove the question section is
    /// the query's verbatim, and prove a test-local port of
    /// `w24_dns_pkt` recomposes the same message byte-for-byte.
    #[test]
    fn response_is_spec_valid_dns() {
        let log = read_anchor(CARRIER_LOG);
        let rline = log
            .lines()
            .find(|l| l.contains("w24 dns rrh="))
            .expect("rrh= line present");
        let hex = rline
            .split("rrh=")
            .nth(1)
            .unwrap()
            .split_whitespace()
            .next()
            .unwrap()
            .trim_end();
        let m = unhex(hex);
        assert_eq!(m.len(), 45, "response length drifted");
        // Header: ID echoed, QR|AA|RD|RA + RCODE 0, QD=1 AN=1.
        assert_eq!(&m[0..2], &QUERY[0..2], "ID not echoed");
        assert_eq!(&m[2..4], &[0x85, 0x80], "flags not 0x8580");
        assert_eq!(&m[4..6], &[0, 1], "QDCOUNT drifted");
        assert_eq!(&m[6..8], &[0, 1], "ANCOUNT drifted");
        assert_eq!(&m[8..12], &[0, 0, 0, 0], "NS/AR nonzero");
        // Question section verbatim: response bytes 12..29 equal
        // the query's question span.
        assert_eq!(&m[12..29], &QUERY[12..29], "question not verbatim");
        // Answer: NAME 0xC00C, TYPE A, CLASS IN, TTL 60, RDLEN 4,
        // RDATA 10.0.2.66.
        assert_eq!(&m[29..31], &[0xc0, 0x0c], "NAME ptr drifted");
        assert_eq!(&m[31..33], &[0, 1], "TYPE drifted");
        assert_eq!(&m[33..35], &[0, 1], "CLASS drifted");
        assert_eq!(&m[35..39], &[0, 0, 0, 60], "TTL drifted");
        assert_eq!(&m[39..41], &[0, 4], "RDLENGTH drifted");
        assert_eq!(&m[41..45], &[0x0a, 0x00, 0x02, 0x42], "RDATA drifted");
        // Byte-exact recomposition: this file's port of
        // w24_dns_pkt must emit the identical DNS message.
        let mut out = [0u8; 256];
        let end = rev_dns_pkt(
            &GUEST_MAC,
            &GUEST_IP,
            GUEST_SPORT,
            QUERY,
            QUERY.len(),
            true,
            &mut out,
        );
        assert_eq!(end, 87, "composed frame length drifted");
        assert_eq!(
            &out[42..end],
            &m[..],
            "recomposed response != guest's rrh bytes"
        );
        // IPv4 header checksum validates; UDP header fields are
        // the wire's contract (sport 53, dport the query's, ulen
        // 8+45).
        assert_eq!(rev_cksum(&out[14..34]), 0, "IP hdr csum bad");
        assert_eq!(
            u16::from_be_bytes([out[34], out[35]]),
            DNS_PORT,
            "sport drifted"
        );
        assert_eq!(
            u16::from_be_bytes([out[36], out[37]]),
            GUEST_SPORT,
            "dport drifted"
        );
        assert_eq!(u16::from_be_bytes([out[38], out[39]]), 53, "ulen drifted");
    }

    /// The UDP checksum fold really validates: the source fold
    /// shape is the pseudo-header-proto-17 two-phase form; the
    /// emitted datagram receiver-folds to 0; the guest's query
    /// carries a nonzero checksum so the wire's `csum != 0`
    /// accept path exercised the fold; and the real UDP stack
    /// delivered the datagram (rx len=45) with no offload
    /// negotiated (NET_FEATURES = MAC|STATUS only).
    #[test]
    fn udp_checksum_fold_validates() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "fn w24_udp_cksum(",
            "ph[9] = 17; // IPPROTO_UDP",
            "let mut s = u32::from(!w21_cksum(&ph)) + u32::from(!w21_cksum(dg));",
            "if csum != 0 && w24_udp_cksum(&gip, &W21_GW_IP, &f[t..t + ulen]) != 0 {",
            "self.dns_k += 1;",
            "let cs = w24_udp_cksum(&W21_GW_IP, gip, &out[t..end]);",
        ] {
            assert!(leg.contains(needle), "linux_leg missing {needle}");
        }
        // The emitted datagram folds to 0 on the receiver side.
        let mut out = [0u8; 256];
        let end = rev_dns_pkt(
            &GUEST_MAC,
            &GUEST_IP,
            GUEST_SPORT,
            QUERY,
            QUERY.len(),
            true,
            &mut out,
        );
        assert_eq!(
            rev_udp_cksum(&GW_IP, &GUEST_IP, &out[34..end]),
            0,
            "emitted datagram does not receiver-fold to 0"
        );
        // The guest's own query datagram: sport 46028, dport 53,
        // ulen 8+29, csum field filled by the sender -- nonzero
        // (Linux never emits a zero IPv4 UDP checksum) and the
        // fold with the field in place is 0.
        let mut dg = Vec::new();
        dg.extend_from_slice(&GUEST_SPORT.to_be_bytes());
        dg.extend_from_slice(&DNS_PORT.to_be_bytes());
        dg.extend_from_slice(&(8u16 + QUERY.len() as u16).to_be_bytes());
        dg.extend_from_slice(&[0, 0]);
        dg.extend_from_slice(QUERY);
        let qc = rev_udp_cksum(&GUEST_IP, &GW_IP, &dg);
        assert_ne!(qc, 0, "query csum is 0 -- accept fold unexercised");
        dg[6..8].copy_from_slice(&qc.to_be_bytes());
        assert_eq!(
            rev_udp_cksum(&GUEST_IP, &GW_IP, &dg),
            0,
            "query datagram does not fold to 0 with field in place"
        );
        // The guest's kernel verified the response in software:
        // the offered feature set is exactly MAC|STATUS -- no
        // csum offload bit is ever negotiated -- and the
        // datagram was delivered (rx len=45): a bad checksum is
        // dropped before the recv.
        let net = read_anchor(NET_RS);
        assert!(
            net.contains("pub const NET_FEATURES: u64 = VIRTIO_NET_F_MAC | VIRTIO_NET_F_STATUS;"),
            "net features gained a csum offload bit"
        );
        let log = read_anchor(CARRIER_LOG);
        assert!(
            log.contains("w24 dns rx len=45"),
            "datagram not delivered to the guest socket"
        );
        assert!(
            !log.contains("w24 dns ckbad"),
            "the wire's checksum gate rejected a datagram"
        );
    }

    /// The guest's parse verifies before printing the verdict:
    /// ID echo + QR + RCODE-0 + ANCOUNT gates precede ok=1; the
    /// question/answer name walks and the TYPE/CLASS/RDLENGTH
    /// bounds all sit on the ok path.
    #[test]
    fn guest_parse_verifies() {
        let src = read_anchor(NETINIT);
        for needle in [
            "static long dns_name_end(const unsigned char *m, size_t n, size_t p)",
            "if (rx >= 12 && rb[0] == 0x24 && rb[1] == 0x07",
            "(fl & 0x8000) && (fl & 0xf) == 0",
            "&& an >= 1)",
            "dns_name_end(rb,\n",
            "ty == 1 && cl == 1",
            "rl == 4",
            // mark strings wrap across C literals -- needle the
            // per-literal fragment.
            "resolved=%u.%u.%u.%u ",
            "ttl=%lu",
            "done ok=%d",
            "recv_wait(ds, rb, sizeof rb, 10000)",
        ] {
            assert!(src.contains(needle), "verify chain missing {needle}");
        }
        // The resolved= print sits inside the RR gate; done ok=
        // prints the gated flag -- both after the verify gate.
        let gate = src
            .find("(fl & 0x8000) && (fl & 0xf) == 0\n                        && an >= 1)")
            .expect("header gate");
        let resolved = src.find("resolved=%u.%u.%u.%u").expect("resolved print");
        let done = src.find("done ok=%d").expect("done print");
        assert!(
            gate < resolved && resolved < done,
            "print ordering inside the verify chain drifted"
        );
    }

    /// The wire exchange is verbatim on the carrier: the wire's
    /// own decode + staging precede the guest's rx; every mark is
    /// present; exactly one query was parsed and one answer
    /// staged; zero drop counters fired.
    #[test]
    fn wire_exchange_verbatim() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w24 dns tx name=w24dns.test id=0x2407 len=29 rc=29 errno=0",
            "w24 dns qry=24070100000100000000000006773234646e7304746573740000010001",
            "[vmm_smoke] w24 dns qry id=0x2407 sport=46028 qtype=1 name=w24dns.test",
            "[vmm_smoke] w24 dns ans staged",
            "w24 dns rx len=45 id=0x2407 flags=0x8580 qd=1 an=1",
            "w24 dns rrh=24078580000100010000000006773234646e7304746573740000010001c00c000100010000003c00040a000242",
            "w24 dns resolved=10.0.2.66 ttl=60",
            "w24 dns done ok=1",
            "[vmm_smoke] w4 run done:",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        // Exactly one query parsed / one answer staged / no drop
        // counters printed.
        assert_eq!(
            log.matches("w24 dns qry id=").count(),
            1,
            "qry count drifted"
        );
        assert_eq!(
            log.matches("w24 dns ans staged").count(),
            1,
            "ans staged count drifted"
        );
        for banned in ["w24 dns nil staged", "w24 dns badq", "w24 dns ckbad"] {
            assert!(
                !log.contains(banned),
                "drop/nil counter fired in the recorded run: {banned}"
            );
        }
        // Ordering that means something on this carrier: the
        // wire's qry precedes its ans; the ans precedes the
        // guest's rx; the rx precedes done. (Guest serial echoes
        // land batched after the wire's own prints -- only
        // wire-internal and cross-stream ordering is asserted.)
        let qry = log.find("[vmm_smoke] w24 dns qry id=").unwrap();
        let ans = log.find("[vmm_smoke] w24 dns ans staged").unwrap();
        let rx = log.find("w24 dns rx len=45").unwrap();
        let done = log.find("w24 dns done ok=1").unwrap();
        let park = log.find("w19 netinit park").unwrap();
        assert!(qry < ans, "wire qry/ans ordering broken");
        assert!(ans < rx, "wire stage/guest rx ordering broken");
        assert!(rx < done, "rx/done ordering broken");
        assert!(
            done < park,
            "DNS block escaped its named window (after w24 done, before w19 netinit park)"
        );
    }

    /// The final census is byte-exact and honest: the dnq/dna/
    /// dno/dnb/dnk fields equal the counts derivable from the
    /// log's own print sites, and the teardown line carries the
    /// claimed zero-drops shape.
    #[test]
    fn census_byte_exact() {
        let log = read_anchor(CARRIER_LOG);
        let con = last_census(&log, "w15net done:");
        assert_eq!(field(con, "dnq"), 1, "dnq drifted");
        assert_eq!(field(con, "dna"), 1, "dna drifted");
        assert_eq!(field(con, "dno"), 0, "dno drifted");
        assert_eq!(field(con, "dnb"), 0, "dnb drifted");
        assert_eq!(field(con, "dnk"), 0, "dnk drifted");
        assert_eq!(field(con, "serr"), 0, "serr drifted");
        assert_eq!(field(con, "nrst"), 0, "nrst drifted");
        assert_eq!(field(con, "pdr"), 0, "pdr drifted");
        assert_eq!(field(con, "st"), 15, "net st drifted");
        assert_eq!(field(con, "dok"), 1, "driver-ok drifted");
        // Census counts equal the print-site counts derivable
        // from the same log -- no inflation.
        assert_eq!(
            field(con, "dnq") as usize,
            log.matches("w24 dns qry id=").count(),
            "dnq != printed queries"
        );
        assert_eq!(
            field(con, "dna") as usize,
            log.matches("w24 dns ans staged").count(),
            "dna != staged answers"
        );
        assert_eq!(
            field(con, "dnb") as usize,
            log.matches("w24 dns badq").count(),
            "dnb != malformed drops"
        );
        assert_eq!(
            field(con, "dnk") as usize,
            log.matches("w24 dns ckbad").count(),
            "dnk != cksum drops"
        );
        assert_eq!(
            field(con, "dno") as usize,
            log.matches("w24 dns nil staged").count(),
            "dno != nil answers"
        );
        // The mid-boot census pair is pre-exchange: dnq=0.
        let censuses: Vec<&str> = log.lines().filter(|l| l.contains("w15net done:")).collect();
        assert_eq!(censuses.len(), 2, "census pair count drifted");
        assert_eq!(field(censuses[0], "dnq"), 0, "early census dnq drifted");
        // The census fields ride the w15net done print.
        let leg = read_anchor(LEG_RS);
        for needle in [
            "print(\" dnq=\");",
            "print_u64(wire.dns_q);",
            "print(\" dna=\");",
            "print_u64(wire.dns_a);",
            "print(\" dno=\");",
            "print_u64(wire.dns_o);",
            "print(\" dnb=\");",
            "print_u64(wire.dns_b);",
            "print(\" dnk=\");",
            "print_u64(wire.dns_k);",
        ] {
            assert!(leg.contains(needle), "census print missing {needle}");
        }
    }

    /// The wire arm is a single door on the named bounds: the
    /// proto-17/dport-53 shape gates the DNS parse; the pend
    /// stage is the same `pend`/`pend_len`/`w14_deliver`
    /// machinery every prior answer rode; the constants carry
    /// the named values.
    #[test]
    fn wire_arm_is_single_door() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W24_DNS_PORT: u16 = 53;",
            "const W24_DNS_ADDR: [u8; 4] = [0x0a, 0x00, 0x02, 0x42]; // 10.0.2.66",
            "const W24_DNS_TTL: u32 = 60;",
            "&& f[23] == 17",
            "&& f[30..34] == W21_GW_IP",
            "dport == W24_DNS_PORT",
            "fn w24_dns_pkt(",
            "let answer = qtype == 1;",
            "self.pend[self.pend_n][..np].copy_from_slice(&p[..np]);",
            "self.pend_len[self.pend_n] = np;",
            "self.pend_n += 1;",
            "self.pend_drop += 1;",
            "[vmm_smoke] w24 dns qry id=",
            "[vmm_smoke] w24 dns ans staged",
            "[vmm_smoke] w24 dns nil staged",
            "[vmm_smoke] w24 dns badq",
            "[vmm_smoke] w24 dns ckbad",
            "pend: [[u8; 256]; 8],",
        ] {
            assert!(leg.contains(needle), "linux_leg missing {needle}");
        }
        // One proto-17/DNS site -- the arm is the only door.
        assert_eq!(
            leg.matches("dport == W24_DNS_PORT").count(),
            1,
            "second :53 arm surfaced"
        );
        assert_eq!(
            leg.matches("w24_dns_pkt(&gmac").count(),
            1,
            "second dns pkt call site surfaced"
        );
    }

    /// The :53-only bound is honestly named: the doc names it;
    /// the arm gates dport==53; the persona's pre-existing :9
    /// UDP probes stayed silent and uncounted.
    #[test]
    fn dns_port_bound_honest() {
        let doc = read_anchor(LANE_DOC);
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains("dport == W24_DNS_PORT"),
            "arm lost the :53 gate"
        );
        // The doc names the bound (some naming of :53-only /
        // other-UDP-unanswered).
        let bounds = doc.find("Bounds").expect("bounds section");
        let tail = &doc[bounds..];
        assert!(
            (tail.contains(":53") || tail.contains("W24_DNS_PORT")) && tail.contains(":9"),
            "lane doc stopped naming the :53-only bound / :9 silence"
        );
        // The :9 probes exist in the persona and stayed silent.
        let src = read_anchor(NETINIT);
        assert!(src.contains("htons(9)"), "persona lost its :9 probe sites");
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(
            log.matches("w24 dns qry id=").count(),
            1,
            "a non-:53 probe parsed as DNS"
        );
    }

    /// Impl scope: the lane delta (impl base..impl tip) touches
    /// exactly the claimed production files -- linux_leg.rs +
    /// net-init.c; zero kernel/src/shared bytes. Merge ancestry:
    /// impl tip is in the merge tip's history. This rev lane
    /// authors zero production bytes (first-parent non-merge
    /// walk from the merge tip).
    #[test]
    fn scope_zero_production_bytes() {
        let prod = diff_names(IMPL_BASE, IMPL_TIP, &["kernel/src", "shared"]);
        assert!(prod.is_empty(), "impl touched kernel/src/shared: {prod:?}");
        let all = diff_names(
            IMPL_BASE,
            IMPL_TIP,
            &["kernel/src", "shared", "init", "vmm_smoke/src", "tools"],
        );
        assert_eq!(
            all,
            vec![
                "tools/linux-guest/src/net-init.c".to_string(),
                "vmm_smoke/src/linux_leg.rs".to_string(),
            ],
            "impl production scope drifted: {all:?}"
        );
        assert!(
            is_ancestor(IMPL_TIP, MERGE_TIP),
            "impl tip not in merge ancestry"
        );
        let rev = lane_authored_names(
            MERGE_TIP,
            &[
                "kernel/src",
                "shared",
                "init",
                "libveridian",
                "tools",
                "vmm_smoke/src",
            ],
        );
        assert!(
            rev.is_empty(),
            "rev lane authored production bytes: {rev:?}"
        );
    }

    /// Records hold the claimed identities: the lane doc's
    /// census/landmarks, the impl sidecar's sha/lines/VERDICT,
    /// the impl pin's 8 tests, the committed `.cmd.txt`
    /// records, the TRACK-U impl row.
    #[test]
    fn docs_sidecar_records_hold() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "0x2407",
            "0x8580",
            "10.0.2.66",
            "0xC00C",
            "29-byte",
            "dnq=1",
            "SOCK_DGRAM",
            "w24dns.test",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        let side = read_anchor(LANE_SIDECAR);
        for needle in [
            CARRIER_SHA,
            "345513",
            "VERDICT",
            "run-w3-linux-guest-r2.sh",
            "--linux-guest-carrier",
        ] {
            assert!(side.contains(needle), "sidecar missing {needle}");
        }
        let pin = read_anchor(IMPL_PIN);
        let n_tests = pin.matches("#[test]").count();
        assert_eq!(n_tests, 8, "impl pin test count drifted");
        let cmd = read_anchor(CARRIER_CMD);
        assert!(cmd.contains("iter1_terminal_marker=observed"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w24-dns-udp |"));
        // The basis file is the merge-tip text: the volatile
        // TRACK-U row is asserted against what this review read,
        // not what later lanes re-aim.
        let base_tracker = git_show(MERGE_TIP, TRACKER);
        assert!(base_tracker.contains("| w24-dns-udp |"));
        let base_leg = git_show(MERGE_TIP, LEG_RS);
        assert!(base_leg.contains("fn w24_dns_pkt("));
    }

    /// Rev-lane bookkeeping: review doc, evidence slices, source
    /// audit, suite-diff, sidecar, TRACK-U END row, lib.rs x3
    /// admits, .gitignore negations, US-ASCII authored bytes.
    #[test]
    fn rev_lane_bookkeeping() {
        for path in [
            REVIEW_DOC,
            "kernel/logs/rev-w24-dns-udp/evidence-slices.log",
            "kernel/logs/rev-w24-dns-udp/source-audit.log",
            "kernel/logs/rev-w24-dns-udp/suite-failed-diff.txt",
            SIDECAR,
            LANE_DOC,
            LANE_SIDECAR,
            CARRIER_LOG,
            CARRIER_CMD,
            IMPL_PIN,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w24_dns_udp\""));
        assert!(lib.contains("| w24-dns-udp-rev |"));
        assert!(lib.contains("pub mod r_rev_w24_dns_udp;"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w24-dns-udp-rev |"));
        assert!(tracker.contains("| w24-dns-udp |"));
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w24-dns-udp/**/*.log",
            "!kernel/logs/rev-w24-dns-udp/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        assert!(successor_admits("pub mod r_rev_w24_dns_udp;"));
        assert!(successor_admits("| w24-dns-udp-rev |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
        assert!(read_anchor(SIDECAR).is_ascii(), "rev sidecar US-ASCII");
    }

    // --- B. defect pins: assert the FIXED state, expected-red
    //        until a corr lane heals the impl surfaces --------

    /// F-W24DNS-REV-1 (n): the TRACK-U `| w24-dns-udp |` row
    /// claims the persona sends "the composed 33-byte query" --
    /// falsified on every surface: the committed C array is 29
    /// bytes, the tx mark reads `len=29 rc=29`, the `qry=` hex
    /// dump is 29 bytes, and the lane doc's own wording is
    /// "29-byte". FIXED: the row no longer names 33 bytes.
    #[test]
    fn defect_n_w24dns_rev1_tracku_query_len() {
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .filter(|l| l.contains("| w24-dns-udp |"))
            .collect::<Vec<_>>();
        assert!(!row.is_empty(), "impl row missing");
        for l in row {
            assert!(
                !l.contains("33-byte"),
                "TRACK-U row still claims a 33-byte query -- the \
                 committed array is 29 bytes (len=29 rc=29 on the wire)"
            );
        }
        // Re-anchor the truth the row must state.
        let log = read_anchor(CARRIER_LOG);
        assert!(log.contains("len=29 rc=29"), "tx mark drifted");
    }

    /// F-W24DNS-REV-2 (n): the arm's answer gate reads only
    /// QTYPE -- `let answer = qtype == 1;` -- and never parses
    /// the question's QCLASS, so a QTYPE=A QCLASS!=IN question
    /// receives a response whose echoed question carries the
    /// non-IN class while the answer RR asserts CLASS IN. The
    /// bound is unnamed anywhere. FIXED (fix-agnostic): the
    /// lane doc's bounds section names the class bound, or the
    /// arm decodes qclass on the A-answer path.
    #[test]
    fn defect_n_w24dns_rev2_qclass_bound() {
        let leg = read_anchor(LEG_RS);
        let arm_gated = leg.contains("qclass");
        let doc = read_anchor(LANE_DOC);
        let bounds = doc.find("Bounds").map(|i| &doc[i..]).unwrap_or("");
        let doc_named = bounds.contains("QCLASS") || bounds.contains("class");
        assert!(
            arm_gated || doc_named,
            "non-IN-class questions still silently get IN answers -- \
             neither the arm gates qclass nor the doc names the bound"
        );
    }

    /// F-W24DNS-REV-3 (n): the lib.rs END-decl comment block for
    /// `pub mod r_w24_dns_udp;` is truncated vs the convention
    /// every sibling decl carries -- the `// Decl at END --
    /// every prior END-reaching reader carries the` lead line is
    /// missing (its `// successor_admits hatch.` tail dangles)
    /// and the `/* Re-aim (w24-dns-udp):` opener never gets its
    /// `// this lane's END decl */` closer. FIXED: the decl
    /// block carries the full template pair.
    #[test]
    fn defect_n_w24dns_rev3_end_decl_pair() {
        let lib = read_anchor(LIB_RS);
        let block = lib.find("// LANE w24-dns-udp").expect("lane decl comment");
        let decl = lib.find("pub mod r_w24_dns_udp;").expect("impl decl");
        assert!(block < decl, "decl comment ordering drifted");
        let window = &lib[block..decl];
        assert!(
            window.contains("Decl at END"),
            "decl block missing the `Decl at END` lead line -- \
             `// successor_admits hatch.` dangles"
        );
        assert!(
            window.contains("this lane's END decl"),
            "decl block missing the `this lane's END decl */` closer -- \
             the Re-aim comment is left open"
        );
    }
}
