# W25-NETLINK-ROUTE -- first rtnetlink (AF_NETLINK/
# NETLINK_ROUTE) end-to-end in the guest

This lane lands the first **route netlink** path in the
guest: `socket(AF_NETLINK, SOCK_RAW, NETLINK_ROUTE)` plus the
`RTM_GETLINK`/`RTM_GETADDR`/`RTM_GETROUTE` multi-part dump
protocol, exercised natively by the guest kernel for its own
caller. The guest already rides a real virtio_net eth0 --
ARP/ICMP/UDP/TCP/HTTP proven by the w19/w24/w25 network
lanes -- but no NETLINK_ROUTE socket or dump mark existed
anywhere in the tree: the kernel's own route-socket ABI was
unexercised until this persona.

A bare initramfs leaves every interface down and unnumbered,
so the persona first does the same ioctl netinit the dns
lane proved (`SIOCSIFADDR`/`SIOCSIFNETMASK`/`SIOCSIFFLAGS` on
an AF_INET control socket: lo = 127.0.0.1/8 + IFF_UP, eth0 =
the staged wire's 10.0.2.15/24 + IFF_UP|IFF_RUNNING, the
negotiated MAC read back via SIOCGIFHWADDR), then SIOCADDRTs
the default route via 10.0.2.2 so the GETROUTE dump has a
main-table dst_len-0 entry to decode. Every bind's `nl_pid`
is the caller's own pid -- the explicit nonzero port-id bind
path, not the kernel's autobind.

The lane proves the whole contract honestly:

- `socket(AF_NETLINK, SOCK_RAW, NETLINK_ROUTE)` returns a
  real fd; `socket(AF_NETLINK, SOCK_RAW, 0xff)` -- a protocol
  number past the MAX_LINKS table -- is refused with
  `-EPROTONOSUPPORT` or `-EINVAL`, verbatim.
- `bind(nl_pid=getpid(), nl_groups=0)` returns rc 0;
  `getsockname` reads the bound port id back -- it must echo
  the pid. A second socket claiming the SAME `nl_pid`
  collides (`-EADDRINUSE` verbatim); a third bound to a
  bogus non-pid port id records whatever the kernel answers
  -- port ids are just numbers, so the rc is honest either
  way.
- `RTM_GETLINK` (`NLM_F_REQUEST|NLM_F_DUMP`,
  `rtgen_family=AF_PACKET`): the recvmsg chain runs until
  `NLMSG_DONE`; EVERY nlmsghdr part in EVERY datagram is
  walked via `NLMSG_OK`/`NLMSG_NEXT` semantics -- a datagram
  may carry several parts, never assumed one-per-recv. The
  dump MUST contain `lo` (ifindex 1, IFLA_OPERSTATE) AND
  `eth0` (the kernel-assigned ifindex, IFLA_IFNAME verbatim);
  every part's type is `RTM_NEWLINK` and every `nlmsg_seq`
  echoes the request byte-exact. An `NLMSG_ERROR` part would
  be an honest failure -- its errno prints verbatim.
- `RTM_GETADDR` (`rtgen_family=AF_INET`): every `RTM_NEWADDR`
  part walked; eth0's row must carry 10.0.2.15/24 byte-exact
  out of the ifaddrmsg + rtattr payloads (IFLA_LOCAL
  preferred over IFLA_ADDRESS -- the peer-vs-local
  distinction), never fabricated; lo's 127.0.0.1 shows
  alongside.
- `RTM_GETROUTE` (`rtgen_family=AF_INET`): every
  `RTM_NEWROUTE` part walked; the default route's presence
  recorded as `dflt=1` iff a main-table (254) dst_len-0
  route carried an RTA_GATEWAY. The gateway prints
  byte-exact (10.0.2.2). If the SIOCADDRT had refused, the
  dump is honest: `dflt=0`.
- Truncation bound: one more GETLINK dump whose FIRST
  datagram lands in a deliberately short 512-byte buffer.
  If a part exceeds the buffer the kernel sets `MSG_TRUNC`
  in `msg_flags` -- the honest bound, recorded verbatim
  (`trunc=0` is honest when every part fit). The dump is
  then drained to `NLMSG_DONE` into the large buffer so no
  half-read cursor survives on the socket.
- Bad message: a bare nlmsghdr with garbage type `0xffff`
  earns the kernel's `NLMSG_ERROR` answer; the negative
  errno field prints verbatim (-95 `-EOPNOTSUPP` observed on
  the host smoke).
- `close()` on the route socket returns rc 0; the `cnt`
  ledger counts completed dumps and the per-kind
  RTM_NEWLINK/NEWADDR/NEWROUTE part totals.

## Stage wire (verbatim marks)

```
w25nl ini pid=1 ppid=0 clk=0
w25nl net ctl=<fd> idx=<eth0 ifindex> lor=0 lup=0 adr=0 \
         msk=0 up=0 mac=<verbatim> tries=<n> ok=1
    # ioctl netinit: lo 127.0.0.1/8 + UP, eth0 10.0.2.15/24
    # + UP|RUNNING, SIOCGIFHWADDR read-back; the index
    # lookup yield-spins while virtnet binds
w25nl drt rc=0 ok=1          # SIOCADDRT default via 10.0.2.2
w25nl skt fd=<fd> ok=1       # socket(AF_NETLINK,SOCK_RAW,NETLINK_ROUTE)
w25nl bnd rc=0 pid=1 bpid=1 ok=1
    # bind + getsockname: the bound port id echoes the pid
w25nl bb2 dup=-98 bogus=<rc> ok=1
    # same-pid second bind -> -EADDRINUSE; bogus port id ->
    # honest rc verbatim (0 if the kernel takes it -- port
    # ids are just numbers)
w25nl bpn rc=<-93|-22> ok=1  # protocol 0xff refused
w25nl lnk rc=0 rcv=<datagrams> parts=<n> links=<n> \
         seqok=<n> lo_idx=1 lo_op=<op> eth_idx=<i> \
         eth_op=<op> err=0 ok=1
    # GETLINK dump: every part RTM_NEWLINK, seq echoed
w25nl adr rc=0 rcv=<n> parts=<n> addrs=<n> seqok=<n> \
         eth_idx=<i> ip=10.0.2.15 pfx=24 lo=1 err=0 ok=1
    # GETADDR: eth0's IPv4 byte-exact + lo sighted
w25nl rte rc=0 rcv=<n> parts=<n> routes=<n> seqok=<n> \
         dflt=1 gw=10.0.2.2 tbl=254 err=0 ok=1
    # GETROUTE: default route via RTA_GATEWAY decoded
w25nl trn rc=<bytes> fl=<msg_flags> trunc=<0|1> rcv=<n> \
         parts=<n> err=0 ok=1
    # the 512-byte MSG_TRUNC bound, then drained to DONE
w25nl bad rc=<len> err=<neg errno> ok=1
    # garbage type 0xffff -> NLMSG_ERROR verbatim
w25nl cls rc=0 ok=1
w25nl cnt dumps=<>=3> links=<>=2> addrs=<>=2> routes=<>=1> ok=1
w25nl all ini=1 net=1 drt=1 skt=1 bnd=1 bb2=1 bpn=1 lnk=1 \
         adr=1 rte=1 trn=1 bad=1 cls=1 cnt=1 ok=1
```

Host-side strace smoke (private pid/mount/net namespace,
dummy `eth0` standing in for virtio_net) verified the whole
syscall chain verbatim before the carrier ran: ioctls, the
`EADDRINUSE` collision, the `EPROTONOSUPPORT` refusal, all
three dumps' multi-part datagrams with `NLM_F_DUMP` flags on
the wire, `msg_flags=MSG_TRUNC` at 512 bytes, and the
`NLMSG_ERROR -EOPNOTSUPP` answer to type `0xffff`.

## Census

The leg counts every stage mark (`ini net drt skt bnd bb2
bpn lnk adr rte trn bad cls cnt all`) at both arm sites --
the THR-line drain and the tail-flush mirror -- and prints
the per-stage ledger as `w25nl done: ini=1 net=1 ... all=1`
strictly after `w25gr done:` in the census block. The
dumps_seen/links_seen/addrs_seen ledgers ride with it: the
`w25nl cnt ` mark's `dumps=`/`links=`/`addrs=` fields are
parsed verbatim at both sites and tail the done line.

## Evidence

`kernel/logs/w25-netlink-route/carrier-release.host-smp1-m768.log`
(verbatim carrier output; the `.cmd.txt` sibling records the
invocation). Pins:
`kernel/tests/r01a-host/src/r_w25_netlink_route.rs`.
