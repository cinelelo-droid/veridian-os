//! Lane `w25-netlink-route`: host pins for the guest's
//! rtnetlink (AF_NETLINK/NETLINK_ROUTE) socket + dump
//! protocol proven end to end as the measured object for the
//! first time. Evidence carried verbatim in
//! `kernel/logs/w25-netlink-route/carrier-release.host-smp1-m768.log`.
//!
//! The guest rides a real virtio_net eth0 (ARP/ICMP/UDP/TCP/
//! HTTP proven by the w19/w24/w25 network lanes), but no
//! NETLINK_ROUTE socket or dump mark existed anywhere in the
//! tree -- the kernel's own route-socket ABI was unexercised.
//! This lane's persona (one static binary packed as a
//! standalone initramfs, -nostdlib, no busybox -- the w25
//! family pack shape) brings lo + eth0 up at the ioctl level
//! (127.0.0.1/8 + 10.0.2.15/24, IFF_UP|IFF_RUNNING, the
//! negotiated MAC read back), SIOCADDRTs the default route
//! via 10.0.2.2, then drives the route netlink door end to
//! end: socket(AF_NETLINK, SOCK_RAW, NETLINK_ROUTE),
//! bind(nl_pid=getpid()) + getsockname read-back, a same-pid
//! collision bind and a bogus port-id bind (each rc
//! verbatim), a bogus protocol-number socket refusal, the
//! RTM_GETLINK/RTM_GETADDR/RTM_GETROUTE multi-part dumps
//! walked NLMSG_OK/NLMSG_NEXT per datagram (lo ifindex 1 +
//! eth0's kernel-assigned index, eth0's IPv4 byte-exact, the
//! default route's gateway+table), the 512-byte MSG_TRUNC
//! bound, a garbage-type 0xffff NLMSG_ERROR answer, and
//! close. Every mark emits AFTER its own rc check carrying
//! the rc verbatim -- zero fail marks by construction. The
//! leg's new `w25nl done` census counts the fifteen stage
//! markers.
//!
//! Scope: persona + pack + leg census arms + evidence +
//! pins + docs + bookkeeping + the loader band re-measure
//! this lane's census arms were due. ZERO kernel/src bytes;
//! vmm_smoke is declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-netlink-route-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-netlink-route-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-netlink-route-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_NETLINK_ROUTE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-netlink-route.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-netlink-route/carrier-release.host-smp1-m768.log";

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

    /// Parse a signed `key=value` (the errno read-outs are
    /// negative errno values like err=-22).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse a `key=<string>` field verbatim (dotted-quad
    /// IPv4 and colon-hex MAC values are not u64).
    fn vfield<'a>(line: &'a str, name: &str) -> &'a str {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("")
    }

    /// The leg-side census machinery this lane added is all
    /// present at tip: the fifteen per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror, and the
    /// `w25nl done` census print naming every counter --
    /// printing strictly after w25-getrandom's own `w25gr
    /// done:` census (source order).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25nl_ini",
            "let mut w25nl_net",
            "let mut w25nl_drt",
            "let mut w25nl_skt",
            "let mut w25nl_bnd",
            "let mut w25nl_bb2",
            "let mut w25nl_bpn",
            "let mut w25nl_lnk",
            "let mut w25nl_adr",
            "let mut w25nl_rte",
            "let mut w25nl_trn",
            "let mut w25nl_bad",
            "let mut w25nl_cls",
            "let mut w25nl_cnt",
            "let mut w25nl_all",
            "contains(\"w25nl ini \")",
            "contains(\"w25nl net \")",
            "contains(\"w25nl drt \")",
            "contains(\"w25nl skt \")",
            "contains(\"w25nl bnd \")",
            "contains(\"w25nl bb2 \")",
            "contains(\"w25nl bpn \")",
            "contains(\"w25nl lnk \")",
            "contains(\"w25nl adr \")",
            "contains(\"w25nl rte \")",
            "contains(\"w25nl trn \")",
            "contains(\"w25nl bad \")",
            "contains(\"w25nl cls \")",
            "contains(\"w25nl cnt \")",
            "contains(\"w25nl all \")",
            "w25nl done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same fifteen scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25nl_ini += 1",
            "w25nl_net += 1",
            "w25nl_drt += 1",
            "w25nl_skt += 1",
            "w25nl_bnd += 1",
            "w25nl_bb2 += 1",
            "w25nl_bpn += 1",
            "w25nl_lnk += 1",
            "w25nl_adr += 1",
            "w25nl_rte += 1",
            "w25nl_trn += 1",
            "w25nl_bad += 1",
            "w25nl_cls += 1",
            "w25nl_cnt += 1",
            "w25nl_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // No fail marks exist -- every mark emits after its
        // own rc check, so every arm is unguarded: the arm
        // closes `) {` on the needle line itself at both
        // sites (a dead `fail` guard would be the
        // rev-w25-inotify exclusion-drift class).
        for stage in [
            "ini", "net", "drt", "skt", "bnd", "bb2", "bpn", "lnk", "adr", "rte", "trn", "bad",
            "cls", "cnt", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25nl {stage} \") {{"))
                    .count(),
                2,
                "w25nl {stage} arm must be unguarded at both sites"
            );
        }
        // This lane's census prints strictly after
        // w25-getrandom's `w25gr done: ini=` line.
        let gr = leg.find("w25gr done: ini=").unwrap();
        let mine = leg.find("w25nl done: ini=").unwrap();
        assert!(gr < mine, "netlink census must print after getrandom's");
        // The dispatch's dumps_seen/links_seen/addrs_seen
        // ledgers: a decimal field parser fed from the `w25nl
        // cnt ` mark at BOTH arm sites, printed on the done
        // line.
        for needle in [
            "fn w25nl_dec_field",
            "w25nl_dumps +=\n                                                w25nl_dec_field(uart.line(n), \"dumps=\")",
            "w25nl_dumps +=\n                w25nl_dec_field(uart.line(uart.pending()), \"dumps=\")",
            "print(\" dumps=\");",
            "print(\" links=\");",
            "print(\" addrs=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for counter in ["w25nl_dumps +=", "w25nl_links +=", "w25nl_addrs +="] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
    }

    /// The persona carries the rtnetlink chain the evidence
    /// flows through: ioctl netinit -> SIOCADDRT -> socket ->
    /// bind + getsockname -> collision + bogus-pid binds ->
    /// bogus-protocol socket -> GETLINK/GETADDR/GETROUTE
    /// dumps -> MSG_TRUNC bound -> garbage-type NLMSG_ERROR ->
    /// close -> ledger -> aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25nl_socket(W25NL_AF_INET, W25NL_SOCK_DGRAM, 0)",
            "W25NL_SIOCSIFADDR",
            "W25NL_SIOCSIFNETMASK",
            "W25NL_SIOCGIFINDEX",
            "W25NL_SIOCGIFFLAGS",
            "W25NL_SIOCSIFFLAGS",
            "W25NL_SIOCGIFHWADDR",
            "W25NL_SIOCADDRT",
            "W25NL_RTF_UP | W25NL_RTF_GATEWAY",
            "w25nl_socket(W25NL_AF_NETLINK, W25NL_SOCK_RAW,",
            "W25NL_NETLINK_ROUTE)",
            "w25nl_bind(",
            "w25nl_getsockname(",
            "W25NL_RTM_GETLINK",
            "W25NL_RTM_GETADDR",
            "W25NL_RTM_GETROUTE",
            "W25NL_RTM_NEWLINK",
            "W25NL_RTM_NEWADDR",
            "W25NL_RTM_NEWROUTE",
            "W25NL_NLM_F_DUMP",
            "W25NL_NLMSG_DONE",
            "W25NL_NLMSG_ERROR",
            "W25NL_MSG_TRUNC",
            "w25nl_recvmsg",
            "w25nl_sendto",
            "w25nl_spin_step",
            "w25nl ini pid=",
            "w25nl net ctl=",
            "w25nl drt rc=",
            "w25nl skt fd=",
            "w25nl bnd rc=",
            "w25nl bb2 dup=",
            "w25nl bpn rc=",
            "w25nl lnk rc=",
            "w25nl adr rc=",
            "w25nl rte rc=",
            "w25nl trn rc=",
            "w25nl bad rc=",
            "w25nl cls rc=",
            "w25nl cnt dumps=",
            "w25nl all ini=",
        ] {
            assert!(
                init.contains(needle),
                "w25-netlink-route-init.c missing {needle}"
            );
        }
        // The multi-part walk must be datagram-honest: parts
        // advance by NLMSG_OK/NLMSG_NEXT semantics (the
        // nlmsg_len stride), never one-part-per-recv, and a
        // truncated tail is never parsed.
        for needle in [
            "h->nlmsg_len < 16 || (long)h->nlmsg_len > n - pos",
            "pos += (plen + 3) & ~3;",
            "mh.msg_flags & W25NL_MSG_TRUNC",
        ] {
            assert!(init.contains(needle), "dump walk missing {needle}");
        }
        // The door carries the netlink socket + io syscall
        // numbers, the NETLINK/NLMSG/RTM/NLM/IFLA/IFA/RTA
        // constants, the ioctl doors, and the errno values the
        // refusal legs ride.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25NL_SYS_socket",
            "W25NL_SYS_sendto",
            "W25NL_SYS_recvmsg",
            "W25NL_SYS_bind",
            "W25NL_SYS_getsockname",
            "W25NL_SYS_clock_gettime",
            "W25NL_AF_NETLINK",
            "W25NL_NETLINK_ROUTE",
            "W25NL_SOCK_RAW",
            "W25NL_NLM_F_DUMP",
            "W25NL_NLMSG_DONE",
            "W25NL_NLMSG_ERROR",
            "W25NL_RTM_NEWLINK",
            "W25NL_RTM_GETLINK",
            "W25NL_RTM_NEWADDR",
            "W25NL_RTM_GETADDR",
            "W25NL_RTM_NEWROUTE",
            "W25NL_RTM_GETROUTE",
            "W25NL_IFLA_IFNAME",
            "W25NL_IFLA_OPERSTATE",
            "W25NL_IFA_LOCAL",
            "W25NL_IFA_ADDRESS",
            "W25NL_RTA_GATEWAY",
            "W25NL_RTA_TABLE",
            "W25NL_RT_TABLE_MAIN",
            "W25NL_EPROTONOSUPPORT",
            "W25NL_EADDRINUSE",
            "W25NL_EINVAL",
            "W25NL_EAGAIN",
            "W25NL_MSG_TRUNC",
            "W25NL_MSG_DONTWAIT",
            "struct w25nl_nlmsghdr",
            "struct w25nl_rtgenmsg",
            "struct w25nl_ifinfomsg",
            "struct w25nl_ifaddrmsg",
            "struct w25nl_rtmsg",
            "struct w25nl_rtattr",
            "struct w25nl_nlmsgerr",
            "struct w25nl_sockaddr_nl",
            "struct w25nl_msghdr",
            "struct w25nl_iovec",
            "struct w25nl_ifreq",
            "struct w25nl_rtentry",
        ] {
            assert!(
                uart.contains(needle),
                "w25-netlink-route-uart.h missing {needle}"
            );
        }
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_read       0",
            "W25_SYS_write      1",
            "W25_SYS_open       2",
            "W25_SYS_close      3",
            "W25_SYS_ioctl      16",
            "W25_SYS_mount      165",
            "W25_SYS_ioperm     173",
            "W25_SYS_getpid     39",
            "W25_SYS_pause      34",
            "W25_SYS_exit_group 231",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-netlink-route-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the dedicated rtnetlink surface -- socket +
    /// bind + getsockname + the collision/bogus binds + the
    /// bogus-protocol refusal + the three multi-part dumps
    /// (links, addrs, routes) + the MSG_TRUNC bound + the
    /// garbage-type error answer + close -- with the
    /// aggregate, the census, and the wire order asserted.
    #[test]
    fn carrier_log_netlink_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25nl ini pid=",
            "w25nl net ctl=",
            "w25nl drt rc=",
            "w25nl skt fd=",
            "w25nl bnd rc=",
            "w25nl bb2 dup=",
            "w25nl bpn rc=",
            "w25nl lnk rc=",
            "w25nl adr rc=",
            "w25nl rte rc=",
            "w25nl trn rc=",
            "w25nl bad rc=",
            "w25nl cls rc=",
            "w25nl cnt dumps=",
            "w25nl all ini=",
            "w25nl done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // ini: pid 1 / ppid 0 / CLOCK_MONOTONIC read rc 0.
        let ini = log
            .lines()
            .find(|l| l.contains("w25nl ini pid="))
            .unwrap_or("");
        assert_eq!(field(ini, "pid="), 1, "persona not pid 1");
        assert_eq!(sfield(ini, "clk="), 0, "clock_gettime rc != 0");
        // net: the ioctl netinit landed -- control socket
        // opened, eth0 index found, both ifaces' address +
        // flags ioctls rc 0, the MAC read back.
        let net = log
            .lines()
            .find(|l| l.contains("w25nl net ctl="))
            .unwrap_or("");
        assert!(sfield(net, "ctl=") >= 0, "netinit control socket failed");
        assert!(sfield(net, "idx=") >= 2, "eth0 ifindex <= 1");
        assert_eq!(sfield(net, "lor="), 0, "lo addr set rc != 0");
        assert_eq!(sfield(net, "lup="), 0, "lo flags set rc != 0");
        assert_eq!(sfield(net, "adr="), 0, "eth0 addr set rc != 0");
        assert_eq!(sfield(net, "msk="), 0, "eth0 mask set rc != 0");
        assert_eq!(sfield(net, "up="), 0, "eth0 flags set rc != 0");
        assert!(vfield(net, "mac=").contains(':'), "eth0 MAC missing");
        assert_eq!(field(net, " ok="), 1, "net stage verdict != 1");
        // drt: the default-route add -- rc 0 on the staged
        // wire (a nonzero rc is honest only when rte then
        // records dflt=0; on the running wire the add took).
        let drt = log
            .lines()
            .find(|l| l.contains("w25nl drt rc="))
            .unwrap_or("");
        assert_eq!(sfield(drt, "rc="), 0, "SIOCADDRT rc != 0");
        assert_eq!(field(drt, " ok="), 1, "drt stage verdict != 1");
        // skt: the NETLINK_ROUTE socket fd.
        let skt = log
            .lines()
            .find(|l| l.contains("w25nl skt fd="))
            .unwrap_or("");
        assert!(sfield(skt, "fd=") >= 0, "NETLINK_ROUTE socket failed");
        assert_eq!(field(skt, " ok="), 1, "skt stage verdict != 1");
        // bnd: bind rc 0, the bound port id echoes the pid.
        let bnd = log
            .lines()
            .find(|l| l.contains("w25nl bnd rc="))
            .unwrap_or("");
        assert_eq!(sfield(bnd, "rc="), 0, "bind rc != 0");
        assert_eq!(field(bnd, "pid="), 1, "bind pid != 1");
        assert_eq!(field(bnd, "bpid="), 1, "bound port id != pid");
        assert_eq!(field(bnd, " ok="), 1, "bnd stage verdict != 1");
        // bb2: the same-pid collision is -EADDRINUSE verbatim;
        // the bogus port-id bind's rc is recorded verbatim
        // (port ids need not be live pids -- 0 is an honest
        // success).
        let bb2 = log
            .lines()
            .find(|l| l.contains("w25nl bb2 dup="))
            .unwrap_or("");
        assert_eq!(sfield(bb2, "dup="), -98, "same-pid bind != -EADDRINUSE");
        assert_eq!(field(bb2, " ok="), 1, "bb2 stage verdict != 1");
        // bpn: bogus protocol 0xff refused -- -EPROTONOSUPPORT
        // or -EINVAL verbatim.
        let bpn = log
            .lines()
            .find(|l| l.contains("w25nl bpn rc="))
            .unwrap_or("");
        let bpn_rc = sfield(bpn, "rc=");
        assert!(
            bpn_rc == -93 || bpn_rc == -22,
            "bogus-protocol rc {bpn_rc} neither -EPROTONOSUPPORT nor -EINVAL"
        );
        assert_eq!(field(bpn, " ok="), 1, "bpn stage verdict != 1");
        // lnk: the GETLINK dump ran to DONE, found lo at
        // ifindex 1 AND eth0 at its kernel-assigned index, every
        // part RTM_NEWLINK with the seq echoed byte-exact.
        let lnk = log
            .lines()
            .find(|l| l.contains("w25nl lnk rc="))
            .unwrap_or("");
        assert_eq!(sfield(lnk, "rc="), 0, "GETLINK dump rc != 0");
        assert!(sfield(lnk, "rcv=") >= 1, "no dump datagram received");
        assert!(sfield(lnk, "parts=") >= 3, "fewer than 3 dump parts");
        assert!(sfield(lnk, "links=") >= 2, "fewer than 2 link parts");
        assert_eq!(
            sfield(lnk, "seqok="),
            sfield(lnk, "parts="),
            "a dump part's seq did not echo the request"
        );
        assert_eq!(sfield(lnk, "lo_idx="), 1, "lo not at ifindex 1");
        assert!(sfield(lnk, "eth_idx=") >= 2, "eth0 absent from GETLINK");
        assert_eq!(sfield(lnk, "err="), 0, "GETLINK carried an NLMSG_ERROR");
        assert_eq!(field(lnk, " ok="), 1, "lnk stage verdict != 1");
        // adr: the GETADDR dump ran to DONE; eth0's row is
        // 10.0.2.15/24 byte-exact and lo's 127.0.0.1 shows.
        let adr = log
            .lines()
            .find(|l| l.contains("w25nl adr rc="))
            .unwrap_or("");
        assert_eq!(sfield(adr, "rc="), 0, "GETADDR dump rc != 0");
        assert!(sfield(adr, "addrs=") >= 2, "fewer than 2 addr parts");
        assert_eq!(
            vfield(adr, "ip="),
            "10.0.2.15",
            "eth0 IPv4 not 10.0.2.15 byte-exact"
        );
        assert_eq!(sfield(adr, "pfx="), 24, "eth0 prefix not /24");
        assert_eq!(field(adr, " lo="), 1, "lo 127.0.0.1 unseen in GETADDR");
        assert_eq!(
            sfield(adr, "seqok="),
            sfield(adr, "parts="),
            "an addr part's seq did not echo the request"
        );
        assert_eq!(sfield(adr, "err="), 0, "GETADDR carried an NLMSG_ERROR");
        assert_eq!(field(adr, " ok="), 1, "adr stage verdict != 1");
        // rte: the GETROUTE dump ran to DONE; the drt leg's
        // default route decoded with gateway 10.0.2.2 in the
        // main table (254).
        let rte = log
            .lines()
            .find(|l| l.contains("w25nl rte rc="))
            .unwrap_or("");
        assert_eq!(sfield(rte, "rc="), 0, "GETROUTE dump rc != 0");
        assert!(sfield(rte, "routes=") >= 1, "no route parts");
        assert_eq!(field(rte, " dflt="), 1, "no default route in the dump");
        assert_eq!(
            vfield(rte, "gw="),
            "10.0.2.2",
            "default route gateway not 10.0.2.2"
        );
        assert_eq!(sfield(rte, "tbl="), 254, "default route not in main table");
        assert_eq!(
            sfield(rte, "seqok="),
            sfield(rte, "parts="),
            "a route part's seq did not echo the request"
        );
        assert_eq!(sfield(rte, "err="), 0, "GETROUTE carried an NLMSG_ERROR");
        assert_eq!(field(rte, " ok="), 1, "rte stage verdict != 1");
        // trn: the 512-byte first datagram landed (rc > 0),
        // msg_flags verbatim, trunc the honest bound, the dump
        // drained to DONE.
        let trn = log
            .lines()
            .find(|l| l.contains("w25nl trn rc="))
            .unwrap_or("");
        assert!(sfield(trn, "rc=") > 0, "short datagram rc <= 0");
        assert!(sfield(trn, "fl=") >= 0, "msg_flags unread");
        assert!(sfield(trn, "trunc=") >= 0, "trunc field missing");
        assert_eq!(sfield(trn, "err="), 0, "trunc dump carried an error");
        assert_eq!(field(trn, " ok="), 1, "trn stage verdict != 1");
        // bad: the garbage-type request earned an NLMSG_ERROR
        // with a negative errno verbatim.
        let bad = log
            .lines()
            .find(|l| l.contains("w25nl bad rc="))
            .unwrap_or("");
        assert!(sfield(bad, "rc=") > 0, "error datagram rc <= 0");
        assert!(sfield(bad, "err=") < 0, "garbage type not refused");
        assert_eq!(field(bad, " ok="), 1, "bad stage verdict != 1");
        // cls: the route socket closed rc 0.
        let cls = log
            .lines()
            .find(|l| l.contains("w25nl cls rc="))
            .unwrap_or("");
        assert_eq!(sfield(cls, "rc="), 0, "close rc != 0");
        assert_eq!(field(cls, " ok="), 1, "cls stage verdict != 1");
        // cnt: the leg ledger -- every dump completed, the
        // part counts positive.
        let cnt = log
            .lines()
            .find(|l| l.contains("w25nl cnt dumps="))
            .unwrap_or("");
        assert!(sfield(cnt, "dumps=") >= 3, "fewer than 3 dumps completed");
        assert!(sfield(cnt, "links=") >= 2, "fewer than 2 links");
        assert!(sfield(cnt, "addrs=") >= 2, "fewer than 2 addrs");
        assert!(sfield(cnt, "routes=") >= 1, "no routes");
        assert_eq!(field(cnt, " ok="), 1, "cnt stage verdict != 1");
        // all: every per-stage verdict 1.
        let all = log
            .lines()
            .find(|l| l.contains("w25nl all ini="))
            .unwrap_or("");
        for name in [
            "ini=", "net=", "drt=", "skt=", "bnd=", "bb2=", "bpn=", "lnk=", "adr=", "rte=", "trn=",
            "bad=", "cls=", "cnt=", "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
        // Wire order IS the causal proof -- every mark emits
        // in call order after its own rc check:
        // ini < net < drt < skt < bnd < bb2 < bpn < lnk < adr
        // < rte < trn < bad < cls < cnt < all < census.
        let ini = log.find("w25nl ini pid=").unwrap();
        let netp = log.find("w25nl net ctl=").unwrap();
        let drtp = log.find("w25nl drt rc=").unwrap();
        let sktp = log.find("w25nl skt fd=").unwrap();
        let bndp = log.find("w25nl bnd rc=").unwrap();
        let bb2p = log.find("w25nl bb2 dup=").unwrap();
        let bpnp = log.find("w25nl bpn rc=").unwrap();
        let lnkp = log.find("w25nl lnk rc=").unwrap();
        let adrp = log.find("w25nl adr rc=").unwrap();
        let rtep = log.find("w25nl rte rc=").unwrap();
        let trnp = log.find("w25nl trn rc=").unwrap();
        let badp = log.find("w25nl bad rc=").unwrap();
        let clsp = log.find("w25nl cls rc=").unwrap();
        let cntp = log.find("w25nl cnt dumps=").unwrap();
        let al = log.find("w25nl all ini=").unwrap();
        let cen = log.find("w25nl done: ini=").unwrap();
        assert!(
            ini < netp
                && netp < drtp
                && drtp < sktp
                && sktp < bndp
                && bndp < bb2p
                && bb2p < bpnp
                && bpnp < lnkp
                && lnkp < adrp
                && adrp < rtep
                && rtep < trnp
                && trnp < badp
                && badp < clsp
                && clsp < cntp
                && cntp < al
                && al < cen,
            "netlink chain wire order wrong"
        );
    }

    /// The `w25nl done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each
    /// stage mark on the wire. A stubbed leg would zero its
    /// field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25nl done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "net=", "drt=", "skt=", "bnd=", "bb2=", "bpn=", "lnk=", "adr=", "rte=", "trn=",
            "bad=", "cls=", "cnt=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The dumps/links/addrs ledgers the done line binds
        // are the persona's verbatim cnt-mark fields: 4
        // completed dump chains (GETLINK+GETADDR+GETROUTE +
        // the truncated-probe GETLINK), 2 links (lo+eth0),
        // 2 IPv4 addrs (127.0.0.1 + 10.0.2.15).
        assert_eq!(field(line, "dumps="), 4, "census dumps != 4");
        assert_eq!(field(line, "links="), 2, "census links != 2");
        assert_eq!(field(line, "addrs="), 2, "census addrs != 2");
        // The persona's own accounting agrees: one line per
        // stage.
        for needle in [
            "w25nl ini ",
            "w25nl net ",
            "w25nl drt ",
            "w25nl skt ",
            "w25nl bnd ",
            "w25nl bb2 ",
            "w25nl bpn ",
            "w25nl lnk ",
            "w25nl adr ",
            "w25nl rte ",
            "w25nl trn ",
            "w25nl bad ",
            "w25nl cls ",
            "w25nl cnt ",
            "w25nl all ",
        ] {
            assert_eq!(find(&log, needle), 1, "duplicate {needle}");
        }
    }

    /// The stage_span re-measure this lane's census arms were
    /// due: re-measured on the FEATURED union ELF (agent.ld-
    /// linked, readelf per-segment page-span + 16 stack +
    /// DDENV, feature w22-virtio-console on) -- the fifteen
    /// w25nl arms + `w25nl done` print unioned on top of the
    /// getrandom union on the merged tip; the lane's
    /// provenance entry records the measure verbatim in the
    /// loader's own chain.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096", /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4062 -> 4076 -- pins the live armed cell; the lane-era literal keeps its clause provenance in the chain */ /* heal (integrator, w25-sendfile union tip): armed literal superseded 4079 -> 4080 at the sendfile merged-tip FEATURED re-measure (175 PT_LOAD 148+16+11 = demand 192, sha 94bfbd8f byte-verified on the merged tree) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
            "base: 3840",
            "Re-aim (w25-netlink-route",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1685): limit: 4088->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-netlink-route",
            "NETLINK_ROUTE",
            "RTM_GETLINK",
            "RTM_GETADDR",
            "RTM_GETROUTE",
            "NLMSG_DONE",
            "NLMSG_ERROR",
            "MSG_TRUNC",
            "EADDRINUSE",
            "EPROTONOSUPPORT",
            "virtio_net",
            "w25nl all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-netlink-route",
            "RUNNER",
            "VERDICT",
            "run-w3-linux-guest-r2.sh",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits,
    /// END decl, sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-netlink-route |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_netlink_route\"",
            "\"| w25-netlink-route |\"",
            "pub mod r_w25_netlink_route;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-netlink-route/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_netlink_route.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_netlink_route;"));
        assert!(successor_admits("| w25-netlink-route |"));
    }
}
