//! Pins for lane `w24-dns-udp` -- the first UDP exchange proved
//! end to end on the answer-on-demand wire: the guest composes a
//! real RFC 1035 DNS query (12-byte header + question section,
//! name `w24dns.test`) on a SOCK_DGRAM socket to the synthesized
//! nameserver 10.0.2.2:53, the wire answers with a spec-valid
//! response, and the guest parses the answer's A record.
//! w21-arp-resolve proved ARP+ICMP rx, w23-tcp-handshake and
//! w24-http-fetch/-complete proved TCP; UDP was only ever
//! exercised as unanswered send probes to :9 -- a full
//! query->response->parse cycle was the untested e2e.
//!
//!   * STAGE (`vmm_smoke/src/linux_leg.rs`): a new `end_tx_frame`
//!     arm for IPv4 proto 17 destined `W21_GW_IP`:`W24_DNS_PORT` --
//!     UDP checksum folded when nonzero (a zero field is RFC 768's
//!     no-checksum, skipped not dropped), the DNS header +
//!     question parsed (stored-name walk: labels < 0x40 to a 0
//!     byte, or a 0xC0 pointer ending the field), then
//!     `w24_dns_pkt` composes the response: ID echoed, flags
//!     QR|AA|RA (+RD echo), the question section verbatim, one A
//!     answer (NAME the 0xC00C compression pointer, CLASS IN,
//!     `W24_DNS_TTL`, `W24_DNS_ADDR` = 10.0.2.66). Staged into
//!     `pend` and delivered by the same `rx_len`/`rx_fill` +
//!     `w14_deliver` machinery every prior answer rode. Non-A
//!     QTYPEs stage an honest ANCOUNT-0 answer; malformed
//!     datagrams and bad checksums drop counted, never silent.
//!     Census ledger `dnq`/`dna`/`dno`/`dnb`/`dnk` on the
//!     `w15net done:` line.
//!   * GUEST (`tools/linux-guest/src/net-init.c`): a fresh
//!     SOCK_DGRAM socket sends the composed 29-byte query
//!     (ID 0x2407, RD set, QD=1, `w24dns.test`, QTYPE A, QCLASS
//!     IN) to 10.0.2.2:53, prints its own wire bytes hex,
//!     `recv_wait`s the response, verifies ID echo + QR + RCODE
//!     0 + ANCOUNT >= 1, skips the question section with the
//!     shared `dns_name_end` walk, parses the first RR's
//!     TYPE/CLASS/RDLENGTH/RDATA, and prints the resolved
//!     address + the `w24 dns done ok=` verdict.
//!
//! Canonical evidence:
//! `kernel/logs/w24-dns-udp/carrier-release.host-smp1-m768.log`.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const NETINIT: &str = "tools/linux-guest/src/net-init.c";
    const PACK: &str = "tools/linux-guest/pack-net-initramfs.sh";
    const LOG: &str = "kernel/logs/w24-dns-udp/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W24_DNS_UDP.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w24-dns-udp.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w24_dns_udp.rs";

    // ---- Model: the UDP :53 answer-on-demand arm -----------------

    /// The proto-17 arm exists, gated on the synthesized peer's
    /// address + DNS port, and the nameserver constants are
    /// pinned (service port, served A-record address, TTL).
    #[test]
    fn udp_dns_arm_and_constants() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W24_DNS_PORT: u16 = 53;",
            "const W24_DNS_ADDR: [u8; 4] = [0x0a, 0x00, 0x02, 0x42];",
            "const W24_DNS_TTL: u32 = 60;",
            "&& f[23] == 17",
            "dport == W24_DNS_PORT",
            "let m = &f[t + 8..t + ulen];",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        // Exactly one proto-17 arm -- the DNS gate's single door.
        assert_eq!(
            leg.matches("&& f[23] == 17").count(),
            1,
            "exactly one UDP arm may exist"
        );
    }

    /// The response composition: `w24_dns_pkt` echoes the query
    /// ID + question verbatim, carries QR|AA|RA (+RD echo),
    /// one A answer via the 0xC00C pointer; `w24_udp_cksum`
    /// fills a real checksum (pseudo-header proto 17).
    #[test]
    fn dns_response_is_spec_valid() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "fn w24_udp_cksum(sip: &[u8; 4], dip: &[u8; 4], dg: &[u8]) -> u16",
            "ph[9] = 17; // IPPROTO_UDP",
            "fn w24_dns_pkt(",
            "msg[0] = qmsg[0];",
            "msg[1] = qmsg[1];",
            "let mut flags = 0x8480u16; // QR | AA | RA",
            "&u16::from(answer).to_be_bytes()",
            "msg[mn] = 0xc0;",
            "msg[mn + 1] = 0x0c;",
            "msg[mn + 12..mn + 16].copy_from_slice(&W24_DNS_ADDR);",
            "out[23] = 17;",
            "w24_udp_cksum(&W21_GW_IP, gip, &out[t..end])",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
    }

    /// The wire-side ledger + prints: every observed or
    /// synthesized stage counted and named, malformed/ckbad
    /// drops explicit, staging through `pend` like every prior
    /// arm.
    #[test]
    fn dns_ledger_and_staging() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "dns_q: u64",
            "dns_a: u64",
            "dns_o: u64",
            "dns_b: u64",
            "dns_k: u64",
            "self.dns_q += 1;",
            "self.dns_a += 1;",
            "self.dns_o += 1;",
            "self.dns_b += 1;",
            "self.dns_k += 1;",
            "print(\"[vmm_smoke] w24 dns qry id=\");",
            "w24 dns ans staged",
            "w24 dns nil staged",
            "w24 dns badq",
            "w24 dns ckbad",
            "self.pend[self.pend_n][..np]",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
    }

    /// The census fields ride the closing `w15net done:` line.
    #[test]
    fn census_carries_dns_fields() {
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
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
    }

    // ---- Guest persona -------------------------------------------

    /// The static /init persona: the composed RFC 1035 query
    /// bytes (ID 0x2407, RD, QD=1, w24dns.test, A/IN), a real
    /// SOCK_DGRAM sendto to 10.0.2.2:53, the verbatim wire-bytes
    /// hex print, the response parse (shared name-field walk,
    /// ID/QR/RCODE/ANCOUNT gates, first-RR RDATA), and the
    /// resolved-address + verdict marks.
    #[test]
    fn guest_persona_contract() {
        let init = read_anchor(NETINIT);
        for needle in [
            "static long dns_name_end(const unsigned char *m, size_t n, size_t p)",
            "socket(AF_INET, SOCK_DGRAM, 0)",
            "ns.sin_port = htons(53);",
            "ns.sin_addr.s_addr = htonl(0x0a000202);",
            "0x24, 0x07,                 /* ID */",
            "0x01, 0x00,                 /* flags: RD */",
            "0x06, 'w', '2', '4', 'd', 'n', 's',",
            "0x04, 't', 'e', 's', 't',",
            "w24 dns tx ",
            "name=w24dns.test id=0x2407",
            "w24 dns qry=%s",
            "recv_wait(ds, rb, sizeof rb, 10000)",
            "w24 dns rx ",
            "resolved=%u.%u.%u.%u ",
            "ttl=%lu",
            "done ok=%d",
        ] {
            assert!(init.contains(needle), "net-init.c missing {needle}");
        }
        let pack = read_anchor(PACK);
        for needle in ["net-init.c", "newc", "initramfs"] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    // ---- Canonical log evidence ----------------------------------

    /// The committed carrier log records the exchange verbatim:
    /// the guest's composed query + its own wire bytes hex, the
    /// wire's parse announce + staged answer, the guest's
    /// received message header + verbatim response head hex,
    /// the parsed A record, and the closing census ledger.
    /// (Guest serial text interleaves mid-line -- persona
    /// needles assert the `[guest]` fragments' content, which
    /// is intact.)
    #[test]
    fn log_records_the_exchange() {
        let log = read_anchor(LOG);
        for needle in [
            "veridian-ldd guest: w24 dns tx name=w24dns.test id=0x2407 len=29 rc=29",
            "veridian-ldd guest: w24 dns qry=24070100000100000000000006773234646e7304746573740000010001",
            "[vmm_smoke] w24 dns qry id=0x2407",
            "qtype=1 name=w24dns.test",
            "[vmm_smoke] w24 dns ans staged",
            "veridian-ldd guest: w24 dns rx len=45 id=0x2407 flags=0x8580 qd=1 an=1",
            "veridian-ldd guest: w24 dns rrh=24078580000100010000000006773234646e7304746573740000010001c00c000100010000003c00040a000242",
            "veridian-ldd guest: w24 dns resolved=10.0.2.66 ttl=60",
            "veridian-ldd guest: w24 dns done ok=1",
            "[vmm_smoke] w15net done:",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "canonical log missing {needle}");
        }
        // The closing net census carries the exchange ledger:
        // one parsed query, one staged answer, zero drops.
        let census = log
            .lines()
            .filter(|l| l.contains("w15net done:"))
            .last()
            .expect("missing w15net census");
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
        assert!(
            field(census, "dnq=") >= 1,
            "no well-formed DNS query reached the arm"
        );
        assert_eq!(field(census, "dna="), 1, "exactly one A answer staged");
        assert_eq!(field(census, "dnb="), 0, "no malformed datagrams");
        assert_eq!(field(census, "dnk="), 0, "no checksum drops");
        assert_eq!(field(census, "serr="), 0, "service errors must be zero");
        assert_eq!(field(census, "nrst="), 0, "NEEDS_RESET must not latch");
        assert!(
            field(census, "pdr=") == 0,
            "the staged answer must find pend room"
        );
        // Ordering that holds across the two streams: the
        // wire's parse announce precedes its stage; the staged
        // answer precedes the guest's recv; the verdict follows.
        // (The guest's serial marks drain batched behind the
        // virtio events, so the guest's tx echo lands after the
        // wire's announce -- serial latency, not causality.)
        let tx = log.find("w24 dns tx name=w24dns.test").expect("no tx mark");
        let qry = log
            .find("[vmm_smoke] w24 dns qry id=0x2407")
            .expect("no qry");
        let ans = log.find("[vmm_smoke] w24 dns ans staged").expect("no ans");
        let rx = log.find("w24 dns rx len=45").expect("no rx mark");
        let done = log.find("w24 dns done ok=1").expect("no verdict");
        assert!(qry < ans, "the parse announce precedes the stage");
        assert!(tx < rx, "the guest's send precedes its recv");
        assert!(ans < rx, "the guest receives the staged answer");
        assert!(rx < done, "the verdict follows the parse");
    }

    // ---- Docs + bookkeeping --------------------------------------

    /// The lane doc names the mechanism + evidence verbatim.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w24-dns-udp",
            "end_tx_frame",
            "W24_DNS_PORT",
            "w24_udp_cksum",
            "w24_dns_pkt",
            "0xC00C",
            "w24dns.test",
            "10.0.2.66",
            "SOCK_DGRAM",
            "dns_name_end",
            "dnq=",
            "resolved=10.0.2.66",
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
        assert!(tracker.contains("| w24-dns-udp |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w24_dns_udp\"",
            "\"| w24-dns-udp |\"",
            "pub mod r_w24_dns_udp;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w24-dns-udp", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w24-dns-udp/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_w24_dns_udp;"));
        assert!(successor_admits("| w24-dns-udp |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(LANE_DOC).is_ascii(), "lane doc US-ASCII");
        assert!(read_anchor(NETINIT).is_ascii(), "net-init.c US-ASCII");
        assert!(read_anchor(SIDECAR).is_ascii(), "sidecar US-ASCII");
    }
}
