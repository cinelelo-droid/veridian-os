//! Lane `w25-dns-resolve`: host pins for the FIRST real DNS
//! resolution end to end from the guest -- getaddrinfo()
//! through the guest's own resolver path, not a hand-built
//! datagram (w24-dns-udp already proved the wire bytes). The
//! persona's nsswitch -> dns chain opens the packed
//! /etc/resolv.conf, emits a real RFC 1035 A query for
//! `w25dr.test` over UDP :53 to the wire's synthesized
//! nameserver 10.0.2.2, parses the real answer, and then USES
//! the resolved value: connect() to the resolved address lands
//! on the wire's live :7 TCP peer for a full
//! handshake/data/FIN session. Evidence carried verbatim in
//! `kernel/logs/w25-dns-resolve/carrier-release.host-smp1-m768.log`.
//!
//! Model side (`vmm_smoke/src/linux_leg.rs`): the existing
//! :53 arm's question-name decode now runs unconditionally and
//! keys a zone select -- the lane's name `w25dr.test` serves
//! `W25_DNS_ADDR` (= `W21_GW_IP`, the gateway's own record, so
//! the resolved value can be dialed), every other name keeps
//! `W24_DNS_ADDR`. `w24_dns_pkt` takes the caller's `rd`
//! (the pinned `W24_DNS_ADDR` literal write stays, then the
//! selected record overwrites it). Wire evidence prints are
//! verbatim: `w25dr qry=<hex>` dumps the received datagram's
//! DNS payload (header + question -- the query's id + qname in
//! the wire log), `w25dr ans=<hex> rd=<dotted>` dumps the
//! emitted response's DNS message (matching id, QR|AA|RD|RA,
//! question verbatim, one A record carrying 10.0.2.2). The
//! `w25dr done: drq= dra= dro=` census line lands after the
//! `w25ud done:` line -- served-session, listen, and datagram
//! censuses stay byte-identical.
//!
//! Emit-after-check: `dr_q` counts inside the well-formed
//! question gate only (a malformed datagram counts `dnb`,
//! never `drq`); `dr_a`/`dr_o` count inside the staged branch
//! only (a full pending queue counts `pdr`, never `dra`).
//! Zero fabricated marks: every census field derives from
//! observed wire bytes; the guest's `w25dr done gai= conn=
//! echo= ok=` derives from the stage rcs each block returned.
//!
//! Scope: evidence + pins + docs + bookkeeping + the leg-side
//! w25dr machinery (vmm_smoke is declared test domain) + the
//! persona + its pack script + the init/src stage_span re-aim
//! the re-measured demand named (lane-tip measure 138 PT_LOAD
//! demand 155 -> band 4043; the union onto the posix-timer
//! tip re-derived 140 PT_LOAD demand 157 -> band 4045 HELD).
//! ZERO kernel/src bytes; ZERO shared/libveridian bytes;
//! init touched only at loader.rs.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-dns-init.c";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-dns-initramfs.sh";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_DNS_RESOLVE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-dns-resolve.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-dns-resolve/carrier-release.host-smp1-m768.log";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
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

    /// The model-side zone machinery and this lane's census
    /// fields are all present in the leg source -- and the w24
    /// arm's own pins still hold verbatim (one dport arm, one
    /// `w24_dns_pkt(&gmac` call, the `W24_DNS_ADDR` literal).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "W24_DNS_PORT",
            "W24_DNS_ADDR",
            "W24_DNS_TTL",
            "W25_DNS_NAME",
            "W25_DNS_ADDR",
            "w25dr.test",
            "fn w24_dns_pkt",
            "w24_udp_cksum",
            "dr_q",
            "dr_a",
            "dr_o",
            "dport == W24_DNS_PORT",
            "&& f[23] == 17",
            "let is_w25 = &nm[..nl] == W25_DNS_NAME;",
            "let rd: &[u8; 4] = if is_w25 {",
            "msg[mn + 12..mn + 16].copy_from_slice(&W24_DNS_ADDR);",
            "msg[mn + 12..mn + 16].copy_from_slice(rd);",
            "w24_dns_pkt(&gmac, &gip, sport, m, qend,\n                                                     answer, rd, &mut p);",
            "w25dr qry=",
            "w25dr ans=",
            " rd=",
            "w25dr done: drq=",
            " dra=",
            " dro=",
            "w24 dns qry id=",
            "w24 dns ans staged",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The pinned w24 call-site shape holds: exactly one
        // `dport == W24_DNS_PORT` arm, exactly one
        // `w24_dns_pkt(&gmac` call.
        assert_eq!(
            leg.matches("dport == W24_DNS_PORT").count(),
            1,
            "dns dport arm must stay unique"
        );
        assert_eq!(
            leg.matches("w24_dns_pkt(&gmac").count(),
            1,
            "w24_dns_pkt call site must stay unique"
        );
    }

    /// The guest init is the real resolver path -- getaddrinfo
    /// through nsswitch on the packed /etc files, the resolved
    /// sockaddr flowing unedited into connect() -- plus the
    /// pack script's /etc resolver files.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "getaddrinfo(\"w25dr.test\", \"7\"",
            "AF_INET",
            "SOCK_STREAM",
            "connect(ts, res->ai_addr,\n",
            "res->ai_addrlen",
            "inet_ntop(AF_INET",
            "resolv_nameserver",
            "\"/etc/resolv.conf\"",
            "nameserver",
            "w25dr init begin",
            "w25dr mounts=%d",
            "w25dr netinit ifup",
            "w25dr resolv ns=%s ok=%d",
            "w25dr gai name=w25dr.test",
            "resolved=%s port=%u nai=%d",
            "conn pr=%d err=%d",
            "send rc=%zd errno=%d",
            "w25dr recv ",
            "rxd=%s",
            "echo ok=",
            "shutw rc=%zd errno=%d",
            "close rc=%d",
            "w25dr tcpdump begin",
            "/proc/net/tcp",
            "done gai=%d conn=%d ",
            "SIOCSIFADDR",
            "spin_step",
            "recv_wait",
        ] {
            assert!(init.contains(needle), "w25-dns-init.c missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-dns-init.c",
            "etc/resolv.conf",
            "nameserver 10.0.2.2",
            "etc/nsswitch.conf",
            "hosts: files dns",
            "etc/hosts",
            "127.0.0.1 localhost",
            "-static -O2",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the guest's getaddrinfo emits a real wire
    /// query (id + qname verbatim in the wire log), the wire's
    /// responder stages a real synthesized answer, the guest's
    /// own parse resolves 10.0.2.2 == the served RDATA, and the
    /// resolved sockaddr drives a live connect() through a full
    /// TCP session. Verbatim markers, ordered.
    #[test]
    fn carrier_log_resolve_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25dr init begin",
            "w25dr mounts=",
            "w25dr netinit ifup",
            "w25dr resolv ns=10.0.2.2 ok=1",
            "w25dr gai name=w25dr.test svc=7 rc=0",
            "w24 dns qry id=",
            "name=w25dr.test",
            "w25dr qry=",
            "w25dr ans=",
            " rd=10.0.2.2",
            "w25dr ai0=10.0.2.2:7",
            "w25dr resolved=10.0.2.2 port=7 nai=1",
            "w25dr conn pr=1 err=0",
            "w25dr send rc=18 errno=0",
            "w25dr recv rc=23 errno=0",
            "w25dr echo ok=1",
            "w25dr close rc=0",
            "w25dr tcpdump begin",
            "w25dr done gai=1 conn=1 echo=1 ok=1",
            "w25dr done: drq=",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // The query's wire form verbatim: the wire-side qry hex
        // (the arm's per-byte 0x%x emit) carries the qname label
        // walk 05'w25dr'04'test'00; the ans hex carries the
        // emitted A record (NAME c00c pointer, TYPE A, CLASS IN,
        // TTL 60, RDLENGTH 4, RDATA 10.0.2.2).
        let qry = log.lines().find(|l| l.contains("w25dr qry=")).unwrap_or("");
        assert!(
            qry.contains("0x50x770x320x350x640x720x40x740x650x730x740x0"),
            "w25dr qry missing the wire qname: {qry}"
        );
        let ans = log.lines().find(|l| l.contains("w25dr ans=")).unwrap_or("");
        assert!(
            ans.contains("0xc00xc0x00x10x00x10x00x00x00x3c0x00x40xa0x00x20x2"),
            "w25dr ans missing the served A record: {ans}"
        );
        // Order: wire observes the query and stages the answer
        // -> the guest's parse resolves -> the live-use session
        // -> the guest's census -> the wire's teardown census.
        // (Guest serial marks land ~2000 lines after the wire
        // events they caused; only wire-internal, same-stream,
        // and true causal links are asserted.)
        let wqry = log.find("w25dr qry=").unwrap();
        let wans = log.find("w25dr ans=").unwrap();
        let resolved = log.find("w25dr resolved=").unwrap();
        let conn = log.find("w25dr conn pr=").unwrap();
        let send = log.find("w25dr send rc=").unwrap();
        let recv = log.find("w25dr recv rc=").unwrap();
        let echo = log.find("w25dr echo ok=1").unwrap();
        let gdone = log.find("w25dr done gai=").unwrap();
        // The census prints at EVERY w15net_done call; the
        // ordered link is the LAST one (the teardown print).
        let census = log.rfind("w25dr done: drq=").unwrap();
        assert!(
            wqry < wans
                && wans < resolved
                && resolved < conn
                && conn < send
                && send < recv
                && recv < echo
                && echo < gdone
                && gdone < census,
            "resolve-proof order wrong"
        );
    }

    /// The `w25dr done:` census fields parse to the measured
    /// values -- one well-formed query for the lane's name
    /// observed, one lane-record answer staged, zero non-A
    /// answers for it. glibc emits exactly one A query for an
    /// AF_INET-hinted getaddrinfo that answers on the first
    /// datagram.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .filter(|l| l.contains("w25dr done:") && l.contains("drq="))
            .last()
            .unwrap_or("");
        assert!(!line.is_empty(), "no w25dr census line");
        assert_eq!(field(line, "drq="), 1);
        assert_eq!(field(line, "dra="), 1);
        assert_eq!(field(line, "dro="), 0);
        // Zero fabricated marks: the wire's lane prints derive
        // from the same counters the census prints (each qry=
        // emit rides dr_q <= 8, each ans= rides dr_a <= 4), so
        // the print counts equal the census fields on this run.
        assert_eq!(find(&log, "w25dr qry="), 1, "qry prints != drq");
        assert_eq!(find(&log, "w25dr ans="), 1, "ans prints != dra");
    }

    /// The resolved value the guest dialed IS the RDATA the
    /// wire served: the wire's `rd=` field and the emitted
    /// record's tail both name 10.0.2.2, the guest's
    /// `resolved=` names 10.0.2.2, and the connect() landed on
    /// the live :7 peer -- its per-stage ledger advanced
    /// exactly one session (tsy/sya/tes/tdt/trp on the served
    /// census line).
    #[test]
    fn resolved_ip_is_served_rdata_and_live_use() {
        let log = read_anchor(CARRIER_LOG);
        let ans = log
            .lines()
            .find(|l| l.contains("w25dr ans=") && l.contains("rd="))
            .unwrap_or("");
        assert!(ans.contains("rd=10.0.2.2"), "served rd wrong: {ans}");
        assert!(
            ans.contains("0xc00xc0x00x10x00x10x00x00x00x3c0x00x40xa0x00x20x2"),
            "emitted RDATA wrong: {ans}"
        );
        let resolved = log
            .lines()
            .find(|l| l.contains("w25dr resolved="))
            .unwrap_or("");
        assert!(
            resolved.contains("resolved=10.0.2.2"),
            "resolved address != served RDATA: {resolved}"
        );
        // The live-use session on the resolved address: the
        // wire's :7 peer saw the handshake + data + close.
        let w15 = log
            .lines()
            .filter(|l| l.contains("w15net done:") && l.contains("tsy="))
            .last()
            .unwrap_or("");
        assert!(!w15.is_empty(), "no w15net census line");
        assert!(field(w15, "tsy=") >= 1, "no SYN observed on :7");
        assert!(field(w15, "tes=") >= 1, "no handshake completed");
        assert!(field(w15, "tdt=") >= 1, "no data segment observed");
        assert!(field(w15, "trp=") >= 1, "no reply pushed");
        assert_eq!(field(w15, "tux="), 0, "unexpected segments on :7");
        assert_eq!(field(w15, "tcb="), 0, "checksum drops on :7");
    }

    /// Emit-after-check, structural: in linux_leg.rs every dr_*
    /// increment sits behind its success branch -- `dr_q`
    /// inside the well-formed question gate (after the
    /// `qd >= 1 && name_end != 0 && qend <= m.len()` check),
    /// `dr_a`/`dr_o` inside the staged branch (after
    /// `self.pend_n += 1;`); in the persona the `w25dr done`
    /// census emits after every stage's rc check (the snprintf
    /// reads ok_gai/ok_conn/ok_echo, each set only on the
    /// stage's own success path).
    #[test]
    fn emit_after_check() {
        let leg = read_anchor(LEG_RS);
        let gate = leg
            .find("qd >= 1 && name_end != 0 && qend <= m.len() && qend <= 198")
            .unwrap();
        let drq = leg.find("self.dr_q += 1;").unwrap();
        // `self.pend_n += 1;` is shared across answer arms --
        // anchor inside this lane's arm (after the zone select).
        let isw = leg.find("let is_w25 = &nm[..nl] == W25_DNS_NAME;").unwrap();
        let staged = isw + leg[isw..].find("self.pend_n += 1;").unwrap();
        let dra = leg.find("self.dr_a += 1;").unwrap();
        let dro = leg.find("self.dr_o += 1;").unwrap();
        assert!(
            gate < drq && staged < dra && staged < dro,
            "dr_* counters must emit after their rc checks"
        );
        let init = read_anchor(INIT_C);
        let gai_ok = init.find("ok_gai = 1;").unwrap();
        let conn_ok = init.find("ok_conn = 1;").unwrap();
        let echo_ok = init.find("ok_echo = 1;").unwrap();
        let done = init.find("w25dr done gai=%d").unwrap();
        assert!(
            gai_ok < done && conn_ok < done && echo_ok < done,
            "guest census must emit after the stage rc checks"
        );
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-dns-resolve",
            "getaddrinfo",
            "resolv.conf",
            "w25dr.test",
            "W25_DNS_NAME",
            "W25_DNS_ADDR",
            "w24_dns_pkt",
            "drq",
            "10.0.2.2",
            "connect",
            "SYNTHESIZED",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-dns-resolve",
            "RUNNER",
            "VERDICT",
            "run-w3-linux-guest-r2.sh",
            "test result:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits, END
    /// decl, sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-dns-resolve |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_dns_resolve\"",
            "\"| w25-dns-resolve |\"",
            "pub mod r_w25_dns_resolve;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-dns-resolve/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_dns_resolve.rs",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_dns_resolve;"));
        assert!(successor_admits("| w25-dns-resolve |"));
    }

    /// The stage_span re-aim the union ELF's re-measure named:
    /// the lane-tip measure was 138 PT_LOAD pages (113+14+11) +
    /// 16 stack + DDENV = demand 155 -> band 4043; unioned onto
    /// the posix-timer tip the FEATURED ELF re-measures 140
    /// PT_LOAD pages (115+14+11) + 16 stack + DDENV = demand
    /// 157 -- the 3888..4045 band holds inside the same fence
    /// headroom (union supersession re-derived at merge).
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor("init/src/loader.rs");
        for needle in ["limit: 4096", "Re-aim (w25-dns-resolve", "demand 157"] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1659): limit: 4045->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// Scope pin: the lane's production delta is
    /// vmm_smoke + tools/linux-guest only -- merge-base..HEAD
    /// touches zero bytes under kernel/src, shared, libveridian,
    /// and init beyond the loader.rs stage_span re-aim (the
    /// declared bookkeeping file the re-measured demand named).
    #[test]
    fn scope_zero_frozen_bytes() {
        let out = Command::new("git")
            .args(["merge-base", "HEAD", "origin/wave1/integration"])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base runs");
        assert!(out.status.success(), "merge-base failed");
        let base = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let range = format!("{base}..HEAD");
        let diff = Command::new("git")
            .args([
                "diff",
                "--name-only",
                range.as_str(),
                "--",
                "kernel/src",
                "shared",
                "libveridian",
            ])
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(diff.status.success(), "git diff failed");
        let touched = String::from_utf8_lossy(&diff.stdout);
        assert!(
            touched.trim().is_empty(),
            "production bytes changed under the frozen surface: {touched}"
        );
        let diff_init = Command::new("git")
            .args(["diff", "--name-only", range.as_str(), "--", "init"])
            .current_dir(repo_root())
            .output()
            .expect("git diff init runs");
        assert!(diff_init.status.success(), "git diff init failed");
        for p in String::from_utf8_lossy(&diff_init.stdout)
            .lines()
            .filter(|l| !l.trim().is_empty())
        {
            assert_eq!(
                p.trim(),
                "init/src/loader.rs",
                "init/ byte outside the stage_span re-aim: {p}"
            );
        }
    }
}
