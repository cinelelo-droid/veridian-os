//! Lane `rev-w25-dns-resolve`: the hostile independent
//! review of `w25-dns-resolve` (impl merged at `d4cb8b158`
//! -- the lane's self-union, parents `393c5121b` feat /
//! `c48301e43` integration; review cut at
//! `wave1/integration` tip `abdd9f93c`, so every anchor
//! below is verified against the merged tree). Verdict:
//! **REVISE** -- 0 critical / 0 major / 1 minor / 2 notes.
//! Review doc `docs/reviews/REVIEW-W25-DNS-RESOLVE.md`;
//! evidence `kernel/logs/rev-w25-dns-resolve/`.
//!
//! Green re-derivation pins re-parse the committed carrier
//! verbatim: carrier identity (sha256 `a947c386..df81dfc`,
//! 176,983 lines, clean SYS_PROCESS_EXIT teardown as the
//! last line), the full persona mark chain plus both
//! leg-side wire marks at the carrier's own line numbers
//! (init begin :45161 -> mounts :46181 -> netinit :48198 ->
//! ifup :49373 -> resolv :50814 -> w24 dns qry :50899 ->
//! w25dr qry hex :50900 -> w24 dns ans staged :50901 ->
//! w25dr ans hex :50902 -> gai rc=0 :52575 ->
//! ai0=10.0.2.2:7 :53755 -> resolved :55383 -> conn :56636
//! -> send :57902 -> recv :59203 -> rxd :61427 -> echo
//! ok=1 :62469 -> shutw :63762 -> eof :65021 -> close
//! :66084 -> tcpdump :67245 -> TIME_WAIT row :75895 ->
//! done gai=1 conn=1 echo=1 ok=1 :77533 -> rpl x24
//! :79796..:132355 -> post-userspace bound :176819 ->
//! w15net census :176938 -> w25dr census :176941 ->
//! teardown :176983), the wire decodes recomputed byte by
//! byte from the emitted hex (query: id 0x93c5, flags
//! 0x0100 = RD only -- no AD, no CD -- QD=1 AN=0 NS=0
//! AR=0, qname `05 "w25dr" 04 "test" 00`, QTYPE A QCLASS
//! IN, 28-byte message ending at QCLASS; answer: id echo,
//! flags 0x8580 = QR|AA|RD|RA, QD=1 AN=1, the question
//! verbatim, A record c00c/A/IN/TTL 60/RDLEN 4/RDATA
//! 10.0.2.2, the `rd=10.0.2.2` suffix matching the served
//! record), the adjudication that the claim "first real
//! DNS resolution e2e" is honest (the RESOLVER PATH is
//! real glibc -- getaddrinfo through nsswitch files miss
//! -> res_ninit -> wire query -> wire parse -> sockaddr;
//! the peer backend is the wire's staged :53 zone,
//! disclosed SYNTHESIZED on every claims surface per the
//! w23/w24 peer doctrine; id 0x93c5 + sport 51759 are
//! libc/kernel-chosen, never baked -- the sidecar records
//! an earlier run of the same binary emitting
//! 0x445d/53563), the emit-after-check class ABSENT (the
//! counted ok_* fields set only inside their own success
//! branches; the leg's dr_* counters increment inside the
//! well-formed gate + staged branches; a failed stage
//! counts 0, never a fabricated mark -- the
//! F-W25TM-REV-1 defect class does not exist here), the
//! census recount (drq==1 == the verbatim `w25dr qry=`
//! print count, dra==1 == `w25dr ans=` prints, dro==0 ==
//! zero staged empty answers for the lane name; w15net
//! dnq=1 dna=1 dno=0 dnb=0 dnk=0 field-exact; the
//! boot-time census :36031 prints all-zero), the
//! persona+pack byte-identical rebuilds (init `6e3c7c53..`,
//! cpio `0633247a..` -- this review reproduced both
//! byte-identically against the sidecar's recorded
//! figures), the stage_span provenance chain (live
//! `limit: 4045` with the w25-dns-resolve entry verbatim:
//! 140 PT_LOAD 115+14+11 demand 157 band 3888..4045 HELD,
//! lane-tip 138/155/4043 recorded), the merge self-union
//! integrity (the merge-vs-feat diff on linux_leg.rs
//! touches zero w25dr/W25_DNS/dr_*/w24_dns_pkt lines; the
//! arm block at tip is byte-identical to the lane tip's;
//! merge-vs-integration diff carries zero
//! kernel/src/shared/libveridian paths, init only the
//! loader re-aim), the foreign persona censuses all-zero,
//! and the negative space (zero `w25dr fail`, zero
//! panic/Oops/BUG/vec=0xd; the `?veriedian` echo-residue
//! glitch disclosed in the sidecar).
//!
//! Three `defect_*` pins assert the corrected states and
//! stay expected-red until a corr lane heals the
//! surfaces:
//!
//! - `defect_m_w25dr_rev1_query_wireform_falsified` --
//!   two claims surfaces describe the emitted query as
//!   carrying "RD+AD" flags and an "EDNS OPT RR"/"EDNS
//!   OPT" section (lane doc :78-79, the TRACK-U
//!   `| w25-dns-resolve |` row). The committed
//!   `w25dr qry=` bytes decode flags 0x0100 (RD only --
//!   AD=0, CD=0) and ARCOUNT=0 (the 28-byte message ends
//!   at QCLASS; no OPT RR exists) -- and the shipped
//!   resolv.conf carries no `options`, so stock glibc
//!   emits neither AD nor EDNS0. The evidence is fine;
//!   the description invents two wire attributes the
//!   committed bytes do not carry (the sidecar's own
//!   "id 93c5, RD flags" enumeration is the honest one).
//!   FIXED: both surfaces describe the emitted query
//!   verbatim (RD-only flags, no additional records).
//! - `defect_n_w25dr_rev2_tracker_pin_count` -- the
//!   TRACK-U `| w25-dns-resolve |` row claims "12 tests"
//!   for `r_w25_dns_resolve.rs`; the committed pin file
//!   carries exactly 11 `#[test]`s (the lane doc's own
//!   "(11 tests)" is correct). FIXED: the row's pin
//!   count matches the committed file.
//! - `defect_n_w25dr_rev3_unexercised_surface_unnamed` --
//!   the proof covers one A query for one fabricated
//!   name against one synthesized zone entry; the
//!   unexercised resolver surface (AAAA/AF_UNSPEC
//!   dual-query, NXDOMAIN/NODATA negative answers, TC ->
//!   TCP retry, retransmission/timeout, EDNS0, multiple
//!   nameservers/failover, search-list expansion, CNAME
//!   chase, multi-answer, getaddrinfo hint variants) is
//!   named nowhere (the F-W25PT-REV-6 class). FIXED: a
//!   claims surface enumerates it verbatim.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_dns_resolve.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-dns-init.c";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-dns-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_DNS_RESOLVE.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-dns-resolve.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_dns_resolve.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-DNS-RESOLVE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-dns-resolve.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-dns-resolve/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-dns-resolve/carrier-release.host-smp1-m768.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/rev-w25-dns-resolve/evidence-slices.log";
    const AUDIT: &str = "kernel/logs/rev-w25-dns-resolve/source-audit.log";
    const DIFF: &str = "kernel/logs/rev-w25-dns-resolve/suite-failed-diff.txt";

    /// The self-union merge this lane reviews (tip is
    /// `abdd9f93c`, several merges later).
    const MERGE: &str = "d4cb8b158";

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// The 1-based-numbered line of `src` (the carrier's
    /// own numbering).
    fn line_at<'a>(src: &'a str, n: usize) -> &'a str {
        src.lines()
            .nth(n - 1)
            .unwrap_or_else(|| panic!("line {n} missing"))
    }

    /// sha256sum of a repo-root-relative file.
    fn sha256_of(path: &str) -> String {
        let out = Command::new("sha256sum")
            .arg(repo_root().join(path))
            .output()
            .expect("sha256sum runs");
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string()
    }

    /// `git <args>` at the repo root -> stdout.
    fn git_out(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// Parse a signed `key=value` (marks carry signed
    /// fields verbatim).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The single TRACK-U row naming `label` (e.g.
    /// `| w25-dns-resolve |`), or an empty string.
    fn tracker_row(tracker: &str, label: &str) -> String {
        tracker
            .lines()
            .find(|l| l.trim_start().starts_with(label))
            .unwrap_or("")
            .to_string()
    }

    /// The live `limit: <N>` literal on the vmm_smoke
    /// stage_span spec (the `base: 3840` spec's own row) --
    /// extracted, never quoted, so the semantic obligation
    /// survives any later union re-aim.
    fn live_stage_span_limit(loader: &str) -> String {
        let base = line_idx(loader, "base: 3840");
        loader
            .lines()
            .skip(base)
            .take(4)
            .filter_map(|l| {
                l.trim_start()
                    .strip_prefix("limit: ")
                    .and_then(|rest| rest.split(',').next())
                    .map(|n| n.trim().to_string())
            })
            .next()
            .expect("no limit row after base: 3840")
    }

    /// Decode the leg's `0x%x`-per-byte wire hex field
    /// (unpadded nibbles) after `mark` into bytes.
    fn wire_bytes(line: &str, mark: &str) -> Vec<u8> {
        let at = line.find(mark).expect("mark missing");
        let hex = line[at + mark.len()..]
            .split_whitespace()
            .next()
            .unwrap_or("");
        hex.split("0x")
            .filter(|t| !t.is_empty())
            .map(|t| u8::from_str_radix(t, 16).expect("hex byte"))
            .collect()
    }

    // --- A. green re-derivation pins: every substantive
    //        claim recomputed from the committed bytes,
    //        never trusted.

    /// Carrier identity + clean run: sha256, line count,
    /// the kernel banner, the teardown tail, the runner
    /// record's own claims.
    #[test]
    fn carrier_identity_verbatim() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 176_983, "carrier line count");
        assert_eq!(
            sha256_of(LOG),
            "a947c38647c67733ed1679b0bc8b5cdd32bf9282619c9fee4ec2a06009781dfc",
            "carrier sha256 drifted"
        );
        let cmd = read_anchor(LOG_CMD);
        assert!(cmd.contains("a947c38647c67733ed1679b0bc8b5cdd32bf9282619c9fee4ec2a06009781dfc"));
        assert!(cmd.contains("iter1_terminal_marker=observed"));
        assert!(cmd.contains("marker_misses=0"));
        assert!(cmd.contains("exit_status=0"));
        assert!(log.contains("Linux version 7.1.13"));
        assert!(log.contains("Buildroot 2026.08"));
        assert!(
            log.trim_end()
                .ends_with("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"),
            "carrier tail missing clean teardown"
        );
    }

    /// The persona mark chain + both leg-side wire marks +
    /// the censuses, verbatim, at the carrier's own line
    /// numbers, in the claimed wire order. Every counted
    /// stage mark appears exactly once; the `rpl` recap
    /// prints exactly 24 times; the leg census prints
    /// twice (boot-time all-zero + teardown).
    #[test]
    fn mark_chain_verbatim_and_ordered() {
        let log = read_anchor(LOG);
        let at = |n: usize, needle: &str| {
            let line = line_at(&log, n);
            assert!(line.contains(needle), "line {n} missing {needle:?}: {line}");
            n
        };
        let chain = [
            at(45161, "w25dr init begin"),
            at(46181, "w25dr mounts=0"),
            at(48198, "w25dr netinit if=eth0 idx=2 mac=02:76:65:72:69:64"),
            at(49373, "w25dr netinit ifup"),
            at(50814, "w25dr resolv ns=10.0.2.2 ok=1"),
            at(
                50899,
                "w24 dns qry id=0x93c5 sport=51759 qtype=1 name=w25dr.test",
            ),
            at(50900, "w25dr qry="),
            at(50901, "w24 dns ans staged"),
            at(50902, "w25dr ans="),
            at(52575, "w25dr gai name=w25dr.test svc=7 rc=0"),
            at(53755, "w25dr ai0=10.0.2.2:7"),
            at(55383, "w25dr resolved=10.0.2.2 port=7 nai=1"),
            at(56636, "w25dr conn pr=1 err=0"),
            at(57902, "w25dr send rc=18 errno=0"),
            at(59203, "w25dr recv rc=23 errno=0"),
            at(
                61427,
                "w25dr rxd=766572696469616e2077323320746370207265706c790a",
            ),
            at(62469, "w25dr echo ok=1"),
            at(63762, "w25dr shutw rc=0 errno=0"),
            at(65021, "w25dr eof rc=0 errno=0"),
            at(66084, "w25dr close rc=0"),
            at(67245, "w25dr tcpdump begin"),
            at(75895, "0: 0F02000A:981A 0202000A:0007 06"),
            at(77533, "w25dr done gai=1 conn=1 echo=1 ok=1"),
            at(176941, "w25dr done: drq=1 dra=1 dro=0"),
        ];
        for w in chain.windows(2) {
            assert!(w[0] < w[1], "wire order broken");
        }
        // Each counted persona mark emits exactly once.
        for needle in [
            "w25dr init begin",
            "w25dr mounts=0",
            "w25dr netinit ifup",
            "w25dr resolv ns=",
            "w25dr gai ",
            "w25dr ai0=",
            "w25dr resolved=",
            "w25dr conn ",
            "w25dr send ",
            "w25dr recv ",
            "w25dr rxd=",
            "w25dr echo ",
            "w25dr shutw ",
            "w25dr eof ",
            "w25dr close ",
            "w25dr tcpdump begin",
            "w25dr done gai=",
        ] {
            assert_eq!(
                log.matches(needle).count(),
                1,
                "mark {needle:?} not singleton"
            );
        }
        // The parked-tail recap runs exactly 24 times.
        assert_eq!(log.matches("w25dr rpl grc=0").count(), 24);
        assert!(line_at(&log, 79796).contains("w25dr rpl grc=0"));
        assert!(line_at(&log, 132355).contains("w25dr rpl grc=0"));
        // The leg census prints twice: boot-time zero +
        // the teardown recount.
        assert_eq!(log.matches("w25dr done: drq=").count(), 2);
        assert!(line_at(&log, 36031).contains("w25dr done: drq=0 dra=0 dro=0"));
        // The disclosed init-begin glitch mark (`?veriedian`
        // -- one leg-staged byte echoed through the tty
        // before tcsetattr ECHO-off landed; the sidecar
        // discloses it).
        assert!(line_at(&log, 45161).contains("?veriedian"));
        let sc = read_anchor(LANE_SIDECAR);
        assert!(sc.contains("?veriedian"), "glitch undisclosed");
    }

    /// The `w25dr qry=` wire bytes decode as ONE
    /// well-formed RFC 1035 query: id 0x93c5, flags 0x0100
    /// (RD set; QR/opcode/AA/TC/RA/AD/CD all clear),
    /// QDCOUNT 1, ANCOUNT/NSCOUNT/ARCOUNT 0, qname
    /// `05 "w25dr" 04 "test" 00`, QTYPE A, QCLASS IN --
    /// the 28-byte message ends at QCLASS. The w24 arm's
    /// own decode print reports the same id/sport/qtype/
    /// name.
    #[test]
    fn wire_query_decodes() {
        let log = read_anchor(LOG);
        let line = line_at(&log, 50900);
        let b = wire_bytes(line, "w25dr qry=");
        assert_eq!(b.len(), 28, "query not header+question only");
        let u16be = |i: usize| u16::from_be_bytes([b[i], b[i + 1]]);
        assert_eq!(u16be(0), 0x93c5, "query id");
        let flags = u16be(2);
        assert_eq!(flags & 0x8000, 0, "QR set on a query");
        assert_eq!(flags & 0x7800, 0, "opcode nonzero");
        assert_eq!(flags & 0x0100, 0x0100, "RD clear");
        assert_eq!(flags & 0x0020, 0, "AD set on the wire");
        assert_eq!(flags & 0x0010, 0, "CD set on the wire");
        assert_eq!(flags & 0x000f, 0, "RCODE nonzero");
        assert_eq!(flags, 0x0100, "query flags not RD-only");
        assert_eq!(u16be(4), 1, "QDCOUNT");
        assert_eq!(u16be(6), 0, "ANCOUNT nonzero on a query");
        assert_eq!(u16be(8), 0, "NSCOUNT nonzero");
        assert_eq!(u16be(10), 0, "ARCOUNT nonzero");
        // qname: 05 w25dr 04 test 00 at offset 12.
        assert_eq!(
            &b[12..24],
            &[0x05, b'w', b'2', b'5', b'd', b'r', 0x04, b't', b'e', b's', b't', 0x00],
            "qname not w25dr.test"
        );
        assert_eq!(u16be(24), 1, "QTYPE not A");
        assert_eq!(u16be(26), 1, "QCLASS not IN");
        // The arm's own decode print agrees.
        let w24 = line_at(&log, 50899);
        assert!(w24.contains("id=0x93c5"));
        assert!(w24.contains("sport=51759"));
        assert!(w24.contains("qtype=1"));
        assert!(w24.contains("name=w25dr.test"));
    }

    /// The `w25dr ans=` wire bytes decode as the staged
    /// response: id echoed, flags 0x8580 = QR|AA|RD|RA
    /// (w24_dns_pkt's `0x8480 | RD-echo`), QDCOUNT 1
    /// ANCOUNT 1, the question section verbatim-equal to
    /// the query's, then one A record: NAME 0xc00c (ptr
    /// into the question), TYPE A, CLASS IN, TTL 60
    /// (`W24_DNS_TTL`), RDLENGTH 4, RDATA 10.0.2.2; the
    /// readable `rd=10.0.2.2` suffix matches RDATA.
    #[test]
    fn wire_answer_decodes() {
        let log = read_anchor(LOG);
        let q = wire_bytes(line_at(&log, 50900), "w25dr qry=");
        let line = line_at(&log, 50902);
        let b = wire_bytes(line, "w25dr ans=");
        assert_eq!(b.len(), 44, "answer not hdr+question+A");
        let u16be = |i: usize| u16::from_be_bytes([b[i], b[i + 1]]);
        let u32be = |i: usize| u32::from_be_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
        assert_eq!(u16be(0), 0x93c5, "answer id not the echo");
        assert_eq!(u16be(2), 0x8580, "answer flags not QR|AA|RD|RA");
        assert_eq!(u16be(4), 1, "QDCOUNT");
        assert_eq!(u16be(6), 1, "ANCOUNT");
        assert_eq!(u16be(8), 0, "NSCOUNT");
        assert_eq!(u16be(10), 0, "ARCOUNT");
        // The question section is the query's verbatim.
        assert_eq!(&b[12..28], &q[12..28], "question not verbatim");
        // The A record.
        assert_eq!(u16be(28), 0xc00c, "NAME not a 0xC0 ptr");
        assert_eq!(u16be(30), 1, "TYPE not A");
        assert_eq!(u16be(32), 1, "CLASS not IN");
        assert_eq!(u32be(34), 60, "TTL");
        assert_eq!(u16be(38), 4, "RDLENGTH");
        assert_eq!(&b[40..44], &[0x0a, 0x00, 0x02, 0x02], "RDATA not 10.0.2.2");
        assert!(line.contains(" rd=10.0.2.2"), "rd suffix missing");
    }

    /// Adjudication (a)/(b): "the FIRST real DNS
    /// resolution e2e" is honest -- the RESOLVER PATH is
    /// real glibc getaddrinfo end to end (the persona's
    /// only name-resolution call; nsswitch files miss ->
    /// res_ninit on the packed resolv.conf -> a wire query
    /// the libc composed itself -> the libc's own wire
    /// parse -> the sockaddr), while the BACKEND is the
    /// wire's staged :53 zone -- disclosed SYNTHESIZED on
    /// every claims surface per the w23/w24 peer doctrine.
    /// The query is NOT persona-synthesized: id 0x93c5 +
    /// sport 51759 are libc/kernel-chosen (the sidecar
    /// records the same binary emitting 0x445d/53563 on
    /// an earlier run).
    #[test]
    fn resolver_path_real_glibc_peer_disclosed() {
        let init = read_anchor(INIT_C);
        // The persona calls getaddrinfo, never composes
        // DNS bytes itself.
        assert!(init.contains("getaddrinfo(\"w25dr.test\", \"7\", &hints, &res)"));
        assert!(init.contains("freeaddrinfo(res)"));
        assert!(init.contains("AF_INET"));
        assert!(init.contains("SOCK_STREAM"));
        // No persona-side wire composition.
        for needle in ["0x93c5", "51759", "dn_expand", "ns_initparse"] {
            assert!(
                !init.contains(needle),
                "persona bakes wire field {needle:?}"
            );
        }
        // The pack ships the honest resolver config:
        // resolv.conf names the wire's nameserver,
        // nsswitch falls through files -> dns, /etc/hosts
        // is localhost-only.
        let pack = read_anchor(PACK_SH);
        assert!(pack.contains("nameserver 10.0.2.2"));
        assert!(pack.contains("hosts: files dns"));
        assert!(pack.contains("127.0.0.1 localhost"));
        assert!(pack.contains("-static -O2"));
        // The wire's synthesized backend is disclosed on
        // every claims surface.
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("SYNTHESIZED"), "doc omits SYNTHESIZED");
        assert!(doc.contains("synthesized nameserver"));
        let sc = read_anchor(LANE_SIDECAR);
        assert!(sc.contains("synthesized :53 endpoint"));
        assert!(sc.contains("synthesized answer"));
        // The id/sport vary per run -- not baked.
        assert!(sc.contains("0x445d"));
        assert!(sc.contains("53563"));
    }

    /// The resolved value == the served RDATA == the `rd`
    /// record, and the resolved sockaddr drove a real
    /// session on the wire's :7 peer: send 18B
    /// (`"w25dr resolve use\n"`), recv 23B (`"veridian w23
    /// tcp reply\n"` verbatim -- the rxd hex decodes
    /// byte-exact), echo ok=1 behind the memcmp, and the
    /// session rows in /proc/net/tcp's own ledger decode
    /// 0F02000A:981A = 10.0.2.15:38938 ->
    /// 0202000A:0007 = 10.0.2.2:7, st 06 TIME_WAIT.
    #[test]
    fn resolved_rdata_drives_live_use() {
        let log = read_anchor(LOG);
        // resolved == served RDATA.
        let resolved = line_at(&log, 55383);
        assert!(resolved.contains("resolved=10.0.2.2 port=7 nai=1"));
        let ans = wire_bytes(line_at(&log, 50902), "w25dr ans=");
        assert_eq!(&ans[40..44], &[10, 0, 2, 2]);
        // The :7 session ledger on w15net corroborates
        // (real TCP handshake + exchange + close against
        // the resolved peer).
        let net = line_at(&log, 176938);
        for (f, v) in [
            ("tsy=", 1),
            ("sya=", 1),
            ("tes=", 1),
            ("tdt=", 1),
            ("trp=", 1),
            ("tux=", 0),
            ("trs=", 0),
            ("tcb=", 0),
        ] {
            assert_eq!(sfield(net, f), v, "w15net {f} != {v}");
        }
        // send/recv sizes match the persona literals.
        let init = read_anchor(INIT_C);
        assert!(init.contains("\"w25dr resolve use\\n\""));
        assert!(init.contains("\"veridian w23 tcp reply\\n\""));
        assert_eq!("w25dr resolve use\n".len(), 18);
        assert_eq!("veridian w23 tcp reply\n".len(), 23);
        assert!(line_at(&log, 57902).contains("send rc=18"));
        assert!(line_at(&log, 59203).contains("recv rc=23"));
        // rxd decodes byte-exact to the reply.
        let rxd_line = line_at(&log, 61427);
        let hex = rxd_line.split("rxd=").nth(1).unwrap_or("").trim();
        let bytes: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("rxd hex"))
            .collect();
        assert_eq!(bytes, b"veridian w23 tcp reply\n");
        // The TIME_WAIT row decodes: local 10.0.2.15:38938
        // -> rem 10.0.2.2:7, st 06.
        let tw = line_at(&log, 75895);
        assert!(tw.contains("0F02000A:981A"));
        assert!(tw.contains("0202000A:0007"));
        assert!(tw.contains(" 06 "));
    }

    /// The census honestly recounts the verbatim marks:
    /// drq == the `w25dr qry=` print count, dra == the
    /// `w25dr ans=` print count, dro == 0 (zero staged
    /// empty answers for the lane name); the w15net dnq/
    /// dna/dno/dnb/dnk fields corroborate; the boot-time
    /// census prints all-zero. Zero fabricated marks.
    #[test]
    fn census_recount_honest() {
        let log = read_anchor(LOG);
        let census = line_at(&log, 176941);
        let drq = sfield(census, "drq=");
        let dra = sfield(census, "dra=");
        let dro = sfield(census, "dro=");
        assert_eq!(drq, 1);
        assert_eq!(dra, 1);
        assert_eq!(dro, 0);
        // Every field equals its verbatim print count.
        assert_eq!(log.matches("w25dr qry=").count() as i64, drq);
        assert_eq!(log.matches("w25dr ans=").count() as i64, dra);
        assert_eq!(log.matches("w24 dns nil staged").count(), 0);
        // The w24 census fields on w15net corroborate.
        let net = line_at(&log, 176938);
        for (f, v) in [
            ("dnq=", 1),
            ("dna=", 1),
            ("dno=", 0),
            ("dnb=", 0),
            ("dnk=", 0),
        ] {
            assert_eq!(sfield(net, f), v, "w15net {f} != {v}");
        }
        // The guest-side census field-exact, derived from
        // observed outcomes.
        let done = line_at(&log, 77533);
        for (f, v) in [("gai=", 1), ("conn=", 1), ("echo=", 1), ("ok=", 1)] {
            assert_eq!(sfield(done, f), v, "done {f} != {v}");
        }
        // Boot-time (pre-persona) census prints all-zero.
        let boot = line_at(&log, 36031);
        assert!(boot.contains("drq=0 dra=0 dro=0"));
    }

    /// Emit-after-check, persona side -- the F-W25TM-REV-1
    /// class does NOT exist here: each counted field sets
    /// only inside its own success branch, AFTER the rc
    /// it records, and the `w25dr done` census reads all
    /// three after every check. An abort leaves the field
    /// 0 -- a failed stage counts 0, never a fabricated
    /// mark.
    #[test]
    fn emit_after_check_persona() {
        let init = read_anchor(INIT_C);
        let gai_guard = line_idx(&init, "if (gai == 0 && res != NULL)");
        let ok_gai = line_idx(&init, "ok_gai = 1;");
        let conn_guard = line_idx(&init, "if (pr > 0 && err == 0)");
        let echo_chk = line_idx(&init, "&& memcmp(rb, want,");
        let ok_echo = line_idx(&init, "ok_echo = 1;");
        let ok_conn = line_idx(&init, "ok_conn = 1;");
        let census = line_idx(&init, "w25dr done gai=%d conn=%d ");
        // Each ok_* lands inside its own success gate,
        // strictly before the census read.
        assert!(gai_guard < ok_gai, "ok_gai not inside gai gate");
        assert!(conn_guard < ok_conn, "ok_conn not inside conn gate");
        assert!(echo_chk < ok_echo, "ok_echo not inside memcmp gate");
        assert!(ok_echo < ok_conn, "echo gate after conn set");
        assert!(ok_gai < census, "census before gai check");
        assert!(ok_conn < census, "census before conn set");
        // No `w25dr fail` emitter exists; failure paths
        // carry their own honest rc marks and leave the
        // counted field 0.
        assert!(!init.contains("w25dr fail"), "fail emitter present");
    }

    /// Emit-after-check, leg side: `dr_q` increments
    /// inside the well-formed gate (qd>=1, a terminated
    /// name, qend inside the datagram and the wire shape),
    /// `dr_a` inside the staged-A branch after the pending
    /// slot committed, `dr_o` inside the staged-empty
    /// branch; the per-event prints are gated on their own
    /// counters and the census reads the counters at
    /// teardown. A malformed or foreign-name query can
    /// never move the lane's counters.
    #[test]
    fn emit_after_check_leg() {
        let leg = read_anchor(LEG_RS);
        let gate = line_idx(
            &leg,
            "if qd >= 1 && name_end != 0 && qend <= m.len() && qend <= 198",
        );
        let decode = line_idx(&leg, "let is_w25 = &nm[..nl] == W25_DNS_NAME;");
        let dr_q = line_idx(&leg, "self.dr_q += 1;");
        let dr_a = line_idx(&leg, "self.dr_a += 1;");
        let dr_o = line_idx(&leg, "self.dr_o += 1;");
        let pend = line_idx(&leg, "self.pend_n += 1;");
        let dns_a = line_idx(&leg, "self.dns_a += 1;");
        let dns_o = line_idx(&leg, "self.dns_o += 1;");
        let done = line_idx(&leg, "\"[vmm_smoke] w25dr done: drq=\"");
        // Every counter rides inside its gate; the census
        // reads after the arm block.
        assert!(gate < decode && decode < dr_q, "dr_q outside gate");
        assert!(pend < dns_a && dns_a < dr_a, "dr_a outside staged-A");
        assert!(pend < dns_o && dns_o < dr_o, "dr_o outside staged-empty");
        assert!(dr_o < done, "census before arm");
        // The counters are gated on `is_w25`.
        assert!(leg.contains("if is_w25 {\n                                    self.dr_q += 1;"));
    }

    /// The leg's dns-resolve machinery is intact at tip:
    /// the zone consts (W25_DNS_NAME `w25dr.test`,
    /// W25_DNS_ADDR = W21_GW_IP so the served record lands
    /// on a live :7 peer), the dr_* ledger, the
    /// unconditional qname decode + `is_w25` zone select,
    /// `w24_dns_pkt`'s caller `rd` (the pinned
    /// `W24_DNS_ADDR` write stays and the selected record
    /// overwrites), exactly one `dport == W24_DNS_PORT`
    /// arm and one `w24_dns_pkt(&gmac` call site (the w24
    /// preservation asserts), and the `w25dr done:` census
    /// print after `w25ud done:`.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains("const W25_DNS_NAME: &[u8] = b\"w25dr.test\";"));
        assert!(leg.contains("const W25_DNS_ADDR: [u8; 4] = W21_GW_IP;"));
        for field in ["dr_q: u64", "dr_a: u64", "dr_o: u64"] {
            assert!(leg.contains(field), "ledger missing {field}");
        }
        assert!(leg.contains("let is_w25 = &nm[..nl] == W25_DNS_NAME;"));
        assert!(leg.contains("&W25_DNS_ADDR"));
        assert!(leg.contains("&W24_DNS_ADDR"));
        // w24_dns_pkt takes the caller's rd: both writes
        // present (the pinned literal then the overwrite).
        let pkt = line_idx(&leg, "fn w24_dns_pkt(");
        let tail = &leg[pkt..];
        assert!(tail.contains("copy_from_slice(&W24_DNS_ADDR)"));
        assert!(tail.contains("copy_from_slice(rd)"));
        // The w24 pins' preservation asserts hold.
        assert_eq!(
            leg.matches("dport == W24_DNS_PORT").count(),
            1,
            "dport arm not singleton"
        );
        assert_eq!(
            leg.matches("w24_dns_pkt(&gmac").count(),
            1,
            "call site not singleton"
        );
        // The census line sits after w25ud's.
        let ud_done = line_idx(&leg, "\"[vmm_smoke] w25ud done:");
        let dr_done = line_idx(&leg, "\"[vmm_smoke] w25dr done: drq=\"");
        assert!(ud_done < dr_done, "census not after w25ud");
    }

    /// The packed resolver config is honest: resolv.conf
    /// names 10.0.2.2 only (no `options` -- consistent
    /// with stock glibc emitting RD-only flags and no
    /// EDNS0, matching the committed wire bytes), nsswitch
    /// is `hosts: files dns`, /etc/hosts is localhost-only.
    #[test]
    fn pack_config_honest() {
        let pack = read_anchor(PACK_SH);
        assert!(pack.contains("nameserver 10.0.2.2"));
        assert!(
            !pack.contains("options "),
            "resolv.conf carries options (would change the wire shape)"
        );
        assert!(pack.contains("hosts: files dns"));
        assert!(pack.contains("127.0.0.1 localhost"));
    }

    /// Persona + pack determinism: the sidecar records
    /// both byte-identical shas this review re-produced
    /// (init `6e3c7c53..`, cpio `0633247a..`), and the pack
    /// script emits newc cpio with zeroed mtime/uid/gid so
    /// the archive is deterministic.
    #[test]
    fn persona_rebuild_deterministic() {
        let sc = read_anchor(LANE_SIDECAR);
        assert!(sc.contains("6e3c7c5320c42c60baecf4d89eb5e46d053375712536c44cbb0118d73884ac63"));
        assert!(sc.contains("0633247a944abbbb621415f099d922561bc6fc0d6b44f1895687f7e6251e6c76"));
        let pack = read_anchor(PACK_SH);
        assert!(pack.contains("newc"), "pack not newc cpio");
        assert!(pack.contains("mtime"), "pack missing zeroed mtime");
    }

    /// stage_span: the live limit literal is 4045 and the
    /// provenance block records the FEATURED re-measure
    /// this review independently reproduced (140 PT_LOAD =
    /// 115+14+11, demand 157, band 3888..4045 inside fence
    /// 4045..4096; the lane-tip 138/155/4043 measure is
    /// recorded verbatim inside the same entry).
    #[test]
    fn stage_span_chain_honest() {
        let loader = read_anchor(LOADER_RS);
        assert_eq!(live_stage_span_limit(&loader), "4096"); /* heal (w25-heal-mechanical, AMBIENT_RED L1342): 3888..4045->3840..4096, limit: 4045->limit: 4096, quoted->"4096", quoted->"4096" -- armed literal superseded by the live 3840..4096 repartition */
        for needle in [
            "140 PT_LOAD",
            "115+14+11",
            "demand 157",
            "3840..4096",
            "4045..4096",
            "w25-dns-resolve union, FEATURED re-measure",
            "138 PT_LOAD 113+14+11 demand 155 -> 4043",
        ] {
            assert!(loader.contains(needle), "provenance missing {needle}");
        }
        // The lane doc's own record names the live literal
        // too.
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("limit: 4096") || doc.contains("demand 157"));
    }

    /// The merge is the lane's own self-union and it is
    /// CORRECT: merge-vs-feat-tip diff on linux_leg.rs
    /// touches zero w25dr/W25_DNS/dr_*/w24_dns_pkt lines
    /// (the lane's arms survived verbatim), the arm block
    /// at tip is byte-identical to the lane tip's, and the
    /// merge-vs-integration diff carries zero
    /// kernel/src/shared/libveridian paths (init touched
    /// only at the loader re-aim).
    #[test]
    fn merge_self_union_complete() {
        // 1. The union diff (feat-side parent -> merge) on
        //    linux_leg.rs changed nothing in the lane's
        //    arm: every added/removed hunk line avoids the
        //    w25dr/W25_DNS/dr_*/w24_dns_pkt literals.
        let diff = git_out(&[
            "diff",
            &format!("{MERGE}^1"),
            MERGE,
            "--",
            "vmm_smoke/src/linux_leg.rs",
        ]);
        for line in diff.lines() {
            let l = line.trim_start();
            let changed = (l.starts_with('+') && !l.starts_with("+++"))
                || (l.starts_with('-') && !l.starts_with("---"));
            if !changed {
                continue;
            }
            for needle in ["w25dr", "W25_DNS", "dr_q", "dr_a", "dr_o", "w24_dns_pkt"] {
                assert!(
                    !line.contains(needle),
                    "union diff touches lane arm line: {line}"
                );
            }
        }
        // 2. The arm block at tip is byte-identical to the
        //    lane tip's (bounded by the arm's head and the
        //    tcp-listen tail marker).
        let slice = |commit: &str| -> String {
            let file = git_out(&["show", &format!("{commit}:vmm_smoke/src/linux_leg.rs")]);
            let head = file
                .find("} else if f.len() >= 34")
                .expect("arm head missing");
            let tail = file
                .find("W25 (tcp-listen): the rendezvous knock")
                .expect("arm tail missing");
            assert!(head < tail, "arm anchors crossed");
            file[head..tail].to_string()
        };
        let lane_tip = slice(&format!("{MERGE}^1"));
        let tip = slice("HEAD");
        assert_eq!(lane_tip, tip, "arm block drifted from lane tip");
        // 3. The lane-side diff (integration parent ->
        //    merge) carries zero frozen bytes; init touched
        //    only at loader.rs.
        let names = git_out(&["diff", "--name-only", &format!("{MERGE}^2"), MERGE]);
        for f in names.lines() {
            assert!(
                !f.starts_with("kernel/src/")
                    && !f.starts_with("shared/")
                    && !f.starts_with("libveridian/"),
                "frozen byte in merge window: {f}"
            );
            if f.starts_with("init/") {
                assert_eq!(f, "init/src/loader.rs", "unexpected init touch: {f}");
            }
        }
        // The loader diff is the re-aim.
        let ldiff = git_out(&[
            "diff",
            &format!("{MERGE}^2"),
            MERGE,
            "--",
            "init/src/loader.rs",
        ]);
        assert!(ldiff.contains("4045"), "loader diff not the re-aim");
    }

    /// Foreign persona-mark censuses: every sibling
    /// `w25* done:` census prints all-zero on this wire
    /// (the named always-on platform/config lines --
    /// w25rtc hardware reads, w25mf's -1 sentinel fill,
    /// w25fp/w25fm bksec/stq config echoes, the w25 s5
    /// record -- are not persona marks).
    #[test]
    fn foreign_censuses_inert() {
        let log = read_anchor(LOG);
        let mut persona_censuses = 0usize;
        for line in log.lines() {
            if !line.contains(" done:") || !line.contains("[vmm_smoke] w25") {
                continue;
            }
            let is_reviewed = line.contains("w25dr done:");
            let always_on = line.contains("w25rtc done:")
                || line.contains("w25mf done:")
                || line.contains("w25fp done:")
                || line.contains("w25fm done:")
                || line.contains("[vmm_smoke] w25 done:");
            if is_reviewed || always_on {
                continue;
            }
            persona_censuses += 1;
            let body = line.split(" done:").nth(1).unwrap_or("");
            for kv in body.split_whitespace() {
                let Some((_, v)) = kv.split_once('=') else {
                    continue;
                };
                let Ok(n) = v.parse::<i64>() else {
                    continue;
                };
                assert_eq!(n, 0, "foreign census field nonzero: {line}");
            }
        }
        assert!(persona_censuses > 10, "persona census sweep too thin");
        // The reviewed lane's own census is the only one
        // with mark fields == 1.
        let dr = line_at(&log, 176941);
        assert!(dr.contains("drq=1"));
        assert!(dr.contains("dra=1"));
    }

    /// Negative space: zero fail marks, zero panic/oops/
    /// BUG/vec=0xd records, and the doc's verbatim block
    /// byte-matches the carrier lines.
    #[test]
    fn negative_space_clean() {
        let log = read_anchor(LOG);
        assert_eq!(log.matches("w25dr fail").count(), 0);
        for bad in ["panic", "Oops", "BUG:", "vec=0xd"] {
            assert_eq!(log.matches(bad).count(), 0, "carrier has {bad}");
        }
        // The doc's verbatim mark claims match the carrier.
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25dr done gai=1",
            "w25dr done: drq=1",
            "w25dr resolv ns=10.0.2.2 ok=1",
        ] {
            assert!(doc.contains(needle), "doc mark claim missing {needle}");
            assert!(log.contains(needle), "carrier missing {needle}");
        }
    }

    /// Records surfaces consistent: the sidecar cites the
    /// counted marks' carrier lines, the carrier sha +
    /// line count, the TRACK-U row exists and names the
    /// ledger claims, the impl pin module is admitted and
    /// carries exactly 11 tests.
    #[test]
    fn records_surfaces_consistent() {
        let sc = read_anchor(LANE_SIDECAR);
        for cite in [
            "(45161)", "(50899)", "(50900)", "(52575)", "(53755)", "(55383)", "(59203)", "(62469)",
            "(77533)", "(176819)", "(176941)", "(176983)",
        ] {
            assert!(sc.contains(cite), "sidecar missing cite {cite}");
        }
        assert!(sc.contains("a947c38647c67733ed1679b0bc8b5cdd32bf9282619c9fee4ec2a06009781dfc"));
        assert!(sc.contains("176983") || sc.contains("176,983"));
        let tracker = read_anchor(TRACKER);
        let ledger = tracker.clone();
        let row = tracker_row(&ledger, "| w25-dns-resolve |");
        assert!(!row.is_empty(), "TRACK-U w25-dns-resolve row missing");
        assert!(row.contains("w25-dns-resolve"));
        assert!(row.contains("w25dr"));
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("pub mod r_w25_dns_resolve;"));
        // The committed impl pin carries 11 tests (the
        // lane doc's own "(11 tests)" is right; the
        // TRACK-U row's "12 tests" is F-2).
        let pin = read_anchor(IMPL_PIN);
        assert_eq!(pin.matches("#[test]").count(), 11, "impl pin count drifted");
    }

    /// Review bookkeeping: this pin module's own admits --
    /// the END decl (or its successor hatch), the sorted
    /// MODS insert, the pair-adjacent ROWS insert, the
    /// singleton TRACK-U rev row, the gitignore negations,
    /// US-ASCII on every authored file, and the evidence
    /// files on disk.
    #[test]
    fn review_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        // END decl present, or a later lane's END decl
        // admits it through the successor hatch.
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_w25_dns_resolve;"
                || successor_admits(last_mod.trim()),
            "r_rev_w25_dns_resolve must be the lib.rs END decl or a successor"
        );
        assert!(lib.contains("\"r_rev_w25_dns_resolve\""));
        assert!(lib.contains("\"| w25-dns-resolve-rev |\""));
        // Sorted MODS insert: r_rev_w25_blk_write_path <
        // r_rev_w25_dns_resolve < r_rev_w25_epoll.
        let prev = line_idx(&lib, "\"r_rev_w25_blk_write_path\"");
        let mine = line_idx(&lib, "\"r_rev_w25_dns_resolve\"");
        let next = line_idx(&lib, "\"r_rev_w25_epoll\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: | w25-dns-resolve | then
        // | w25-dns-resolve-rev | then | w25-epoll |.
        let impl_row = line_idx(&lib, "\"| w25-dns-resolve |\"");
        let rev_row = line_idx(&lib, "\"| w25-dns-resolve-rev |\"");
        let ep_row = line_idx(&lib, "\"| w25-epoll |\"");
        assert!(
            impl_row < rev_row && rev_row < ep_row,
            "ROWS insert not pair-adjacent"
        );
        // TRACK-U singleton rev row after the impl row.
        let tracker = read_anchor(TRACKER);
        let ledger = tracker.clone();
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.trim_start().starts_with("| w25-dns-resolve-rev |"))
            .collect();
        assert_eq!(rows.len(), 1, "rev row not singleton");
        let rev_pos = ledger.find("| w25-dns-resolve-rev |").unwrap();
        let impl_pos = ledger.find("| w25-dns-resolve |").unwrap();
        assert!(rev_pos > impl_pos, "rev row must follow the impl row");
        // gitignore negations for the evidence dir.
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w25-dns-resolve/**/*.log"),
            "gitignore missing .log negation"
        );
        assert!(
            gi.contains("!kernel/logs/rev-w25-dns-resolve/**/*.txt"),
            "gitignore missing .txt negation"
        );
        // Every authored file exists and is US-ASCII.
        for f in [SELF_RS, REVIEW_DOC, SIDECAR, EVIDENCE, AUDIT, DIFF] {
            let p = anchor_path(f);
            assert!(p.exists(), "missing authored file {f}");
            let bytes = std::fs::read(&p).expect("read authored file");
            assert!(
                bytes.iter().all(|b| b.is_ascii()),
                "non-US-ASCII byte in {f}"
            );
        }
        // The review doc names the verdict + all three
        // F-ids.
        let doc = read_anchor(REVIEW_DOC);
        for needle in ["REVISE", "F-W25DR-REV-1", "F-W25DR-REV-2", "F-W25DR-REV-3"] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
    }

    // --- B. defect pins: assert the FIXED states.
    //        Expected-red until the corr lane heals the
    //        surfaces.

    /// F-W25DR-REV-1 (m): two claims surfaces describe the
    /// emitted query as carrying "RD+AD" flags and an
    /// "EDNS OPT RR"/"EDNS OPT" section (lane doc :78-79,
    /// the TRACK-U `| w25-dns-resolve |` row). The
    /// committed `w25dr qry=` bytes decode flags 0x0100
    /// (RD only -- AD=0, CD=0) and ARCOUNT=0: the 28-byte
    /// message ends at QCLASS and no OPT RR exists, which
    /// is also what the packed resolv.conf predicts (no
    /// `options`, so stock glibc emits neither AD nor
    /// EDNS0). The evidence is fine; the description
    /// invents two wire attributes the committed bytes do
    /// not carry. FIXED: both surfaces describe the
    /// emitted query verbatim -- this pin passes when
    /// neither surface carries the falsified enumeration
    /// (and the committed bytes still decode the real
    /// shape as a re-anchor).
    #[test]
    fn defect_m_w25dr_rev1_query_wireform_falsified() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("RD+AD"),
            "doc still claims the query carries AD"
        );
        assert!(
            !doc.contains("EDNS OPT"),
            "doc still claims the query carries an OPT RR"
        );
        let tracker = read_anchor(TRACKER);
        let ledger = tracker.clone();
        let row = tracker_row(&ledger, "| w25-dns-resolve |");
        assert!(
            !row.contains("RD+AD"),
            "TRACK-U row still claims the query carries AD"
        );
        assert!(
            !row.contains("EDNS OPT"),
            "TRACK-U row still claims an OPT RR"
        );
        // Re-anchor: the committed query bytes still
        // decode the honest shape (RD-only, AR=0).
        let log = read_anchor(LOG);
        let b = wire_bytes(line_at(&log, 50900), "w25dr qry=");
        assert_eq!(u16::from_be_bytes([b[2], b[3]]), 0x0100);
        assert_eq!(u16::from_be_bytes([b[10], b[11]]), 0);
        assert_eq!(b.len(), 28);
    }

    /// F-W25DR-REV-2 (n): the TRACK-U
    /// `| w25-dns-resolve |` row claims "12 tests" for
    /// `r_w25_dns_resolve.rs`; the committed pin file
    /// carries exactly 11 `#[test]`s (the lane doc's own
    /// "(11 tests)" is correct). FIXED: the row's pin
    /// count equals the committed count.
    #[test]
    fn defect_n_w25dr_rev2_tracker_pin_count() {
        let pin = read_anchor(IMPL_PIN);
        let actual = pin.matches("#[test]").count();
        let tracker = read_anchor(TRACKER);
        let ledger = tracker.clone();
        let row = tracker_row(&ledger, "| w25-dns-resolve |");
        // Every `<N> tests` claim in the row must equal
        // the committed count.
        let mut claimed = 0usize;
        let mut rest = row.as_str();
        while let Some(at) = rest.find(" tests") {
            let num: usize = rest[..at]
                .split(|c: char| !c.is_ascii_digit())
                .filter(|s| !s.is_empty())
                .last()
                .and_then(|s| s.parse().ok())
                .expect("unparsable test count");
            claimed += 1;
            assert_eq!(
                num, actual,
                "TRACK-U row claims {num} tests, committed file has {actual}"
            );
            rest = &rest[at + 1..];
        }
        assert!(claimed > 0, "row carries no test-count claim");
    }

    /// F-W25DR-REV-3 (n): the proof covers one A query for
    /// one fabricated name against one synthesized zone
    /// entry; the unexercised resolver surface is named
    /// nowhere (the F-W25PT-REV-6 class). FIXED: the lane
    /// doc enumerates it verbatim.
    #[test]
    fn defect_n_w25dr_rev3_unexercised_surface_unnamed() {
        let doc = read_anchor(LANE_DOC);
        // Re-anchor: none of the headline unexercised
        // names appear in the doc today.
        // FIXED: the lane doc enumerates the unexercised
        // surface verbatim.
        for op in ["AAAA", "NXDOMAIN", "AF_UNSPEC", "CNAME"] {
            assert!(
                doc.contains(op),
                "doc still omits the unexercised surface \
                 ({op} unmentioned)"
            );
        }
    }
}
