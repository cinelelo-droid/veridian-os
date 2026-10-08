//! Lane `w25-ipv6`: host pins for the FIRST IPv6 path
//! end-to-end in the guest -- AF_INET6 socket/connect/bind/
//! listen/getsockname + ::1 loopback + eth0's kernel-
//! assigned link-local + a UDP6 wire leg to a SYNTHESIZED
//! peer + the verbatim refusal bounds. Evidence carried
//! verbatim in
//! `kernel/logs/w25-ipv6/carrier-release.host-smp1-m768.log`.
//!
//! Every prior net leg was IPv4 (w21 arp-icmp ping, w23
//! tcp-handshake, w24 http-fetch, w25-tcp-listen
//! accept+connect, w25-udp-datagram, w25-dns-resolve): the
//! AF_INET6 door (nr 41 socket / 42 connect / 49 bind /
//! 50 listen / 51 getsockname) and the guest's v6 stack
//! (addrconf's link-local bring-up, the ::1 loopback pair,
//! NDP resolution over the virtio wire) were never
//! exercised. This lane walks the whole surface: ifup of
//! lo+eth0 -> the kernel's own /proc/net/if_inet6 ledger
//! verbatim -> eth0's fe80::/10 link-local (the persona
//! polls the ledger; DAD solicitations are counted never
//! answered -- an NA against the guest's own tentative
//! address would veto it; accept_dad=0 posts the address
//! immediately) -> a REAL in-process ::1 TCP6 session
//! (connect to ::1:9666 + accept() on the listener returns
//! the session's other end; the accepted socket's
//! getpeername must equal the connector's getsockname
//! tuple; byte-exact full-duplex io -- no fork: the
//! nested guest's post-fork COW faults are unreliable) ->
//! a connect+accept on an in6addr_any :::9667 listener (the
//! wildcard-vs-loopback bind semantics) -> the guest's own
//! getsockname/getpeername literals -> byte-exact
//! send/recv -> a ::1 UDP6 datagram pair -> the wire leg:
//! sendto() to the SYNTHESIZED peer fe80::2:9566 -- the
//! guest's NDP NS egresses, the wire stages the NA (hop
//! 255 per RFC 4861's security check) and folds the
//! request's mandatory v6 checksum before staging the
//! `W25V6-REPLY`+nonce answer -> recvfrom returns the
//! peer literal + scope id -> the three refusal bounds
//! verbatim (-ENETUNREACH/-EADDRNOTAVAIL on an unreachable
//! site-local, -EADDRNOTAVAIL on a never-assigned bind,
//! -EADDRINUSE on the held ::1 tuple). Router solicitations
//! are counted never answered -- an RA would install ::/0
//! and collapse the -ENETUNREACH bound.
//!
//! Scope: evidence + pins + docs + bookkeeping + the
//! leg-side w25v6 machinery (vmm_smoke is declared test
//! domain) + the persona + pack script + the init/src
//! stage_span re-aim the re-measured demand named (the
//! loader's own denial line: demand 160 vs band
//! 3888..4047 -> 3888..4048, inside the fence). ZERO
//! kernel/src bytes; ZERO shared/libveridian bytes; init
//! touched only at loader.rs.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-ipv6-init.c";
    const DOOR_H: &str = "tools/linux-guest/src/w25-ipv6-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-ipv6-initramfs.sh";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_IPV6.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-ipv6.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-ipv6/carrier-release.host-smp1-m768.log";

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

    /// The model-side v6 machinery and this lane's census
    /// fields are all present in the leg source.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "W25V6_PEER",
            "W25V6_PORT",
            "W25V6_REQ",
            "W25V6_ANS",
            "fn w25v6_cksum6",
            "fn w25v6_na_pkt",
            "fn w25v6_udp6_pkt",
            "v6_nsq",
            "v6_nas",
            "v6_dad",
            "v6_rsq",
            "v6_udq",
            "v6_uda",
            "v6_udv",
            "v6_udb",
            "v6_udk",
            "v6_udf",
            "v6_unx",
            "0x86dd",
            "w25v6 done: nsq=",
            " nas=",
            " dad=",
            " rsq=",
            " udq=",
            " uda=",
            " udv=",
            " udb=",
            " udk=",
            " udf=",
            " unx=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
    }

    /// The guest init carries the whole v6 scenario (ifup ->
    /// ledger -> ::1 listener child -> wildcard accept -> the
    /// name literals -> byte-exact io -> ::1 UDP6 pair -> the
    /// link-local wire leg -> the three refusal bounds ->
    /// census + verdict + parked recaps).
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25v6_socket",
            "W25V6_AF_INET6",
            "W25V6_SOCK_STREAM",
            "W25V6_SOCK_DGRAM",
            "w25v6_connect",
            "w25v6_bind",
            "w25v6_listen",
            "w25v6_accept",
            "w25v6_getsockname",
            "w25v6_sendto",
            "w25v6_shutdown",
            "/proc/net/if_inet6",
            "\"ifup\"",
            "\"if6\"",
            "\"ll\"",
            "\"lsk\"",
            "\"lbn\"",
            "\"wbn\"",
            "\"lst\"",
            "\"con\"",
            "\"gsn\"",
            "\"acp\"",
            "\"apn\"",
            "\"gpn\"",
            "\"tx\"",
            "\"rx\"",
            "\"eco\"",
            "\"cls\"",
            "\"wac\"",
            "\"usb\"",
            "\"ubn\"",
            "\"utx\"",
            "\"urx\"",
            "\"udp\"",
            "\"wsk\"",
            "\"wtx\"",
            "\"wrx\"",
            "\"wck\"",
            "\"rf1\"",
            "\"rf2\"",
            "\"rf3\"",
            "\"done\"",
            "\"verdict\"",
            "\"rpl\"",
            "w25v6 fail",
            "W25V6_ENETUNREACH",
            "W25V6_EADDRNOTAVAIL",
            "W25V6_EADDRINUSE",
            "W25V6Q",
            "W25V6-REPLY",
            "tcp6dump",
            "udp6dump",
        ] {
            assert!(init.contains(needle), "w25-ipv6-init.c missing {needle}");
        }
    }

    /// The lane-local door header carries what the frozen
    /// shared door lacks (the 6-argument sendto/recvfrom
    /// wrapper + the v6 uapi layouts) -- extended lane-local,
    /// shared header untouched.
    #[test]
    fn lane_local_door_documented() {
        let hdr = read_anchor(DOOR_H);
        for needle in [
            "w25v6_sc6",
            "W25V6_SYS_socket",
            "W25V6_SYS_connect",
            "W25V6_SYS_bind",
            "W25V6_SYS_listen",
            "W25V6_SYS_getsockname",
            "W25V6_AF_INET6",
            "w25v6_sockaddr_in6",
            "lane-local",
        ] {
            assert!(hdr.contains(needle), "w25-ipv6-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in ["w25-ipv6-init", "newc", "initramfs.cpio"] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the full ordered chain -- both interfaces up,
    /// ::1 in the kernel's ledger, the fe80::/10 link-local,
    /// the ::1 listener + wildcard listener bound and
    /// listening, the ::1 connect, the accept off the ::1
    /// listener, the accepted socket's own peer name == the
    /// connector's getsockname tuple, both name syscalls,
    /// full-duplex byte-exact io, the wildcard accept, the ::1
    /// UDP6 pair, the wire leg (request observed -> answer
    /// staged -> recvfrom -> verify), the three refusal bounds,
    /// and the census. No fork: the post-fork child's COW stack
    /// faults are unreliable under this nested guest, so the
    /// ::1 session runs as a REAL in-process loopback pair
    /// (accept() on the listener returns the session's other
    /// end -- every socket verb is a real syscall).
    #[test]
    fn carrier_log_v6_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25v6 ini pid=1 ppid=0",
            "w25v6 ifup idx=",
            " lo ad=00000000000000000000000000000001",
            "w25v6 ll ad=fe80:",
            "w25v6 lsk fd=",
            "w25v6 lbn rc=0 ad=::1 pt=9666 ok=1",
            "w25v6 wbn rc=0 ad=:: pt=9667 ok=1",
            "w25v6 lst rc=0 ok=1",
            "w25v6 con rc=0 peer=::1 pt=9666 ok=1",
            "w25v6 gsn rc=0",
            "w25v6 acp fd=",
            " any=0",
            "w25v6 apn rc=0",
            " eq=1 ok=1",
            "w25v6 gpn rc=0",
            " pt=9666 ok=1",
            "w25v6 tx w=13 r=13 ok=1",
            "w25v6 rx w=13 r=13 rxd=",
            "w25v6 eco ok=1",
            "w25v6 cls sd=0 cl=0",
            "w25v6 wac fd=",
            " any=1",
            "w25v6 usb fd=",
            "w25v6 ubn rc=0 ad=::1 pt=9668 ok=1",
            "w25v6 utx rc=10 dst=::1 pt=9668 ok=1",
            "w25v6 urx rc=10",
            "w25v6 udp ok=1",
            "w25v6 wsk fd=",
            "w25v6 wtx rc=10 dst=fe80::2 pt=9566",
            "w25v6 wrx rc=15",
            "w25v6 wck ok=1",
            "w25v6 rf1 rc=",
            "w25v6 rf2 rc=-99 en=EADDRNOTAVAIL ad=2001:db8::5 ok=1",
            "w25v6 rf3 rc=-98 en=EADDRINUSE ad=::1 pt=9666 ok=1",
            "w25v6 tcp6dump begin",
            "w25v6 udp6dump begin",
            "w25v6 done if6=1 ll=1 lis=1 con=1 acp=1 apn=1 gsn=1 gpn=1 io=1 wac=1 udp=1 wir=1 rf=1 ok=1",
            "w25v6 verdict bm=0x1fffffff ok=1",
            "w25v6 rpl bm=0x1fffffff",
            "w25v6 done: nsq=",
            "[vmm_smoke] w25v6 nsq ",
            "[vmm_smoke] w25v6 na staged",
            "[vmm_smoke] w25v6 req nonce=0x25a6e22",
            "[vmm_smoke] w25v6 ans staged",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // Order: ifup -> the ledger -> the link-local -> the
        // binds -> the listen -> the connect -> self name ->
        // the accept -> the accepted peer name -> the peer name
        // -> full-duplex io -> close -> wildcard accept ->
        // ::1 dgram pair -> the wire leg's request ->
        // staged NA -> staged answer -> recvfrom -> verify ->
        // refusal bounds -> census -> verdict.
        let up = log.find("w25v6 ifup idx=").unwrap();
        let ledger = log.find(" lo ad=00000000000000000000000000000001").unwrap();
        let ll = log.find("w25v6 ll ad=fe80:").unwrap();
        let lbn = log.find("w25v6 lbn rc=0").unwrap();
        let wbn = log.find("w25v6 wbn rc=0").unwrap();
        let lst = log.find("w25v6 lst rc=0 ok=1").unwrap();
        let con = log.find("w25v6 con rc=0").unwrap();
        let gsn = log.find("w25v6 gsn rc=0").unwrap();
        let acp = log.find("w25v6 acp fd=").unwrap();
        let apn = log.find("w25v6 apn rc=0").unwrap();
        let gpn = log.find("w25v6 gpn rc=0").unwrap();
        let tx = log.find("w25v6 tx w=13").unwrap();
        let rx = log.find("w25v6 rx w=13").unwrap();
        let wac = log.find("w25v6 wac fd=").unwrap();
        let utx = log.find("w25v6 utx rc=10").unwrap();
        let urx = log.find("w25v6 urx rc=10").unwrap();
        let wtx = log.find("w25v6 wtx rc=10").unwrap();
        let wrx = log.find("w25v6 wrx rc=15").unwrap();
        let wck = log.find("w25v6 wck ok=1").unwrap();
        let rf1 = log.find("w25v6 rf1 rc=").unwrap();
        let census = log
            .find("w25v6 done if6=1 ll=1 lis=1 con=1 acp=1 apn=1 gsn=1")
            .unwrap();
        assert!(
            up < ledger
                && ledger < ll
                && ll < lbn
                && lbn < wbn
                && wbn < lst
                && lst < con
                && con < gsn
                && gsn < acp
                && acp < apn
                && apn < gpn
                && gpn < tx
                && tx < rx
                && rx < wac
                && wac < utx
                && utx < urx
                && urx < wtx
                && wtx < wrx
                && wrx < wck
                && wck < rf1
                && rf1 < census,
            "v6-proof order wrong"
        );
    }

    /// The wire-leg causality: the wire observed the guest's
    /// NS for the peer and staged the NA BEFORE the guest's
    /// datagram arrived, then folded the request's checksum
    /// and staged the reply before recvfrom returned it.
    #[test]
    fn wire_leg_causal() {
        let log = read_anchor(CARRIER_LOG);
        let nsq = log.find("[vmm_smoke] w25v6 nsq ").unwrap();
        let nas = log.find("[vmm_smoke] w25v6 na staged").unwrap();
        let udq = log.find("[vmm_smoke] w25v6 req nonce=").unwrap();
        let ans = log.find("[vmm_smoke] w25v6 ans staged").unwrap();
        let wrx = log.find("w25v6 wrx rc=15").unwrap();
        assert!(
            nsq < nas && nas < udq && udq < ans && ans < wrx,
            "wire-leg causal order wrong"
        );
    }

    /// The `w25v6 done:` wire census fields parse to the
    /// measured values -- the NS observed + answered, the
    /// datagram folded + answered + verify-folded, zero
    /// anomalies; the guest's own DAD/RS/MLD traffic counted
    /// never answered (the lane's deliberate non-answers).
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .filter(|l| l.contains("w25v6 done:") && l.contains("nsq="))
            .last()
            .unwrap_or("");
        assert!(!line.is_empty(), "no w25v6 census line");
        assert_eq!(field(line, "nsq="), 1);
        assert_eq!(field(line, "nas="), 1);
        assert_eq!(field(line, "udq="), 1);
        assert_eq!(field(line, "uda="), 1);
        assert_eq!(field(line, "udv="), 1);
        assert_eq!(field(line, "udb="), 0);
        assert_eq!(field(line, "udk="), 0);
        assert_eq!(field(line, "udf="), 0);
        // dad/rsq/unx are observed-not-asserted: the guest's
        // own NDP/MLD traffic is counted, never answered --
        // presence unpinned (the wire's answer discipline is
        // what the lane claims).
        assert!(line.contains(" dad="), "dad field missing");
        assert!(line.contains(" rsq="), "rsq field missing");
        assert!(line.contains(" unx="), "unx field missing");
    }

    /// The ::1 session's two endpoints agree inside the
    /// process: the accepted socket's getpeername literal
    /// names the SAME ephemeral the connecting socket's
    /// getsockname read -- one session, one kernel, one port.
    /// The apn mark's own eq=1 is the guest-side check; this
    /// pin re-derives it from the two printed literals.
    #[test]
    fn loopback_session_tuple_honest() {
        let log = read_anchor(CARRIER_LOG);
        let gsn = log
            .lines()
            .find(|l| l.contains("w25v6 gsn rc=0"))
            .unwrap_or("");
        let apn = log
            .lines()
            .find(|l| l.contains("w25v6 apn rc=0"))
            .unwrap_or("");
        assert!(
            gsn.contains("ad=::1") && apn.contains("ad=::1") && apn.contains("eq=1"),
            "loopback literals missing: gsn={gsn} apn={apn}"
        );
        let gpt = field(gsn, "pt=");
        let apt = field(apn, "pt=");
        assert!(gpt > 0, "connector ephemeral missing");
        assert_eq!(gpt, apt, "connector/accepted port literals disagree");
    }

    /// The guest's own kernel ledgers corroborate: the
    /// /proc/net/tcp6 dump carries the wildcard listener's
    /// :::9667 LISTEN row and the /proc/net/udp6 dump carries
    /// the bound ::1:9668 row (0000...:25C2 with st 07, and
    /// the wildcard 9667 row as 0000...:25C3 st 0A).
    #[test]
    fn guest_stack_ledgers_honest() {
        let log = read_anchor(CARRIER_LOG);
        let at = log.find("w25v6 tcp6dump begin").unwrap();
        let tail = &log[at..];
        let end = tail.find("w25v6 udp6dump begin").unwrap_or(tail.len());
        let tcp6 = &tail[..end];
        assert!(
            tcp6.contains(":25C3"),
            "tcp6 dump missing the :::9667 listener row"
        );
        assert!(
            tcp6.contains(" 0A "),
            "tcp6 dump missing a LISTEN (st 0A) row"
        );
        let u6 = log.find("w25v6 udp6dump begin").unwrap();
        let utail = &log[u6..];
        assert!(
            utail.contains(":25C4"),
            "udp6 dump missing the ::1:9668 row"
        );
    }

    /// The refusal bounds are verbatim errno names -- the
    /// site-local connect got the fib6's verbatim refusal and
    /// the assigned-address binds got theirs.
    #[test]
    fn refusal_bounds_verbatim() {
        let log = read_anchor(CARRIER_LOG);
        let rf1 = log
            .lines()
            .find(|l| l.contains("w25v6 rf1 rc="))
            .unwrap_or("");
        // fib6's answer to an unreachable site-local is
        // -ENETUNREACH or -EADDRNOTAVAIL verbatim -- either is
        // a real refusal; the pin holds the mark's ok bit.
        assert!(
            rf1.contains("en=ENETUNREACH") || rf1.contains("en=EADDRNOTAVAIL"),
            "rf1 not a verbatim refusal: {rf1}"
        );
        assert!(rf1.contains(" ok=1"), "rf1 mark not ok: {rf1}");
        assert!(find(&log, "w25v6 rf2 rc=-99 en=EADDRNOTAVAIL") >= 1);
        assert!(find(&log, "w25v6 rf3 rc=-98 en=EADDRINUSE") >= 1);
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-ipv6",
            "AF_INET6",
            "w25v6_cksum6",
            "W25V6_PEER",
            "if_inet6",
            "SYNTHESIZED",
            "NDP",
            "nsq",
            "udv",
            "ENETUNREACH",
            "FIXED",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-ipv6",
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
        assert!(tracker.contains("| w25-ipv6 |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in ["\"r_w25_ipv6\"", "\"| w25-ipv6 |\"", "pub mod r_w25_ipv6;"] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-ipv6/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_ipv6.rs",
            "tools/linux-guest/src/w25-ipv6-init.c",
            "tools/linux-guest/src/w25-ipv6-uart.h",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_ipv6;"));
        assert!(successor_admits("| w25-ipv6 |"));
    }

    /// The stage_span re-aim the union ELF's demand named:
    /// this tree's FEATURED union measure put demand at 160
    /// (the v6 arm grew the first PT_LOAD one page,
    /// 117 -> 118; the loader's own denial line printed
    /// `demand 160` verbatim) -- band 3888..4048 inside the
    /// same fence headroom.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor("init/src/loader.rs");
        for needle in ["limit: 4096", "Re-aim (w25-ipv6", "demand 160"] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1676): limit: 4048->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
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
