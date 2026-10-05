# w25-ipv6 -- first IPv6 path end-to-end, ::1 loopback + link-local wire leg

Datagram leg dispatched on `feat/w25-ipv6` off
`origin/wave1/integration`. Every prior net path was IPv4:
w21's arp-resolve + icmp ping, w23's tcp-handshake, w24's
http-fetch, w25-tcp-listen's inbound accept+connect, the
w25-udp-datagram round trip, w25-dns-resolve's glibc
resolver. The AF_INET6 door -- nr 41 `socket` / 42
`connect` / 49 `bind` / 50 `listen` / 51 `getsockname`
(+ getpeername, sendto, recvfrom, shutdown) -- and the
guest's whole v6 stack (addrconf link-local bring-up, the
::1 loopback pair, NDP over the virtio wire) had never been
exercised. This lane walks it end to end.

## What the persona proves (guest-side, all real)

The persona `tools/linux-guest/src/w25-ipv6-init.c` is a
`-nostdlib` static `/init` over the lane-local door
`w25-ipv6-uart.h` (the frozen shared `w25-proc-uart.h` tops
out at five-argument syscalls; `sendto`/`recvfrom` need
six, so the lane-local header carries `w25v6_sc6` -- the
shared door is untouched, documented in the header).
Packed by `tools/linux-guest/pack-w25-ipv6-initramfs.sh`
(standalone newc cpio). Mark discipline is the lane's:
`w25v6 <stage>` emits only after its own rc check; aborts
ride `w25v6 fail <stage>` (the `fail` token makes needle
aliasing structurally impossible); the census `w25v6 done`
carries only fields derived from observed rcs.

Stage map:

1. **ifup** -- an AF_INET6/SOCK_DGRAM control socket (its
   open is itself the first nr-41 evidence) drives
   SIOCGIFFLAGS/SIOCSIFFLAGS on `lo` and `eth0`: a bare
   initramfs leaves both DOWN, and addrconf only posts v6
   addresses for an UP iface. eth0 registers
   asynchronously under virtnet, so SIOCGIFINDEX yield-spins
   on a 90 s deadline.
2. **if6** -- `/proc/net/if_inet6` read + every row printed
   verbatim (`w25v6 if6 <name> ad=<32hex> sc=<dec>`); the
   `lo` row MUST carry ::1 -- the loopback door the whole
   lane rides.
3. **ll** -- poll the ledger for eth0's fe80::/10 row:
   addrconf writes it once the iface is up. The persona
   first writes `accept_dad=0` to
   `/proc/sys/net/ipv6/conf/eth0/accept_dad` -- the nested
   guest's timer wheel stalls DAD's tentative window
   indefinitely, so the lane opts the interface out of
   duplicate-address detection (the wire's `dad=` field
   counts 0; NDP itself is still proven real by the peer
   NS the wire answers). The wire never answers a guest
   DAD NS anyway (an NA against the guest's own tentative
   address would veto it), so the row's presence is the
   kernel's own verdict.
4. **lsk/lbn + wbn + lst** -- two listeners:
   `bind(::1, 9666)` for the ::1 session door and
   `bind(in6addr_any, 9667)` for the wildcard semantics
   proof; `listen(fd, 4)` on both.
5. **con/gsn/acp/apn/gpn/tx/rx/eco/cls** -- THE ::1 STREAM
   SESSION, REAL both ends in one process:
   `connect(::1:9666)` completes the loopback handshake
   inside the connecting task's own syscall path;
   `getsockname` reads the auto-bound ::1 ephemeral;
   `accept` on the listener returns the session's OTHER
   kernel endpoint (the accepted socket's `ad=::1` proves
   it answered on the ::1-bound listener, `any=0`);
   `getpeername` on the ACCEPTED socket names the SAME
   ::1 ephemeral the connector's getsockname read (the
   `apn` mark's `eq=1`) -- two kernel endpoints agreeing
   on one tuple, a stronger both-ends proof than a
   synthesized far end. `getpeername` on the connector
   reads `::1:9666`; `w25v6 lo req\n` / `w25v6 lo rep\n`
   exchange byte-exact across the accepted pair both
   directions; shutdown+close on all three fds.
   NO FORK: an earlier revision's post-fork child never
   survived its first post-fork stack touch under this
   nested guest (the run's `w15 excd v=0xe` ledger carries
   the repeating #PFs at call-instruction stack pushes) --
   the in-process pair exercises every same door with the
   fork machinery's fault surface removed.
6. **wac** -- the wildcard proof: a second stream socket
   connects to `::1:9667` and the `in6addr_any`-bound
   listener accepts it in-process (`any=1` on the accepted
   socket's local name).
7. **usb/ubn/utx/urx/udp** -- the ::1 UDP6 pair: a bound
   `::1:9668` dgram socket receives the persona's own
   sendto of `W25V6L`+nonce BE32; recvfrom's peer tuple
   names the sender's auto-bound ::1 endpoint.
8. **wsk/wtx/wrx/wck** -- THE WIRE LEG: `sendto` 10 bytes
    `W25V6Q`+nonce `0x25a6e22` to the SYNTHESIZED peer
    `fe80::2:9566` (scope = eth0's ifindex). The guest's
    NDP NS egresses to solicited-node multicast, the wire
    stages the NA, the datagram follows with the mandatory
    v6 checksum filled; `recvfrom` returns the 15-byte
    `W25V6-REPLY`+nonce with peer literal fe80::2:9566 and
    the eth0 scope id. Transient -EADDRNOTAVAIL/-EINVAL
    while DAD finishes is reissued between yield-steps.
9. **rf1/rf2/rf3** -- the refusal bounds verbatim:
    `connect` to unreachable site-local `fec0::dead:1`
    answers -ENETUNREACH/-EADDRNOTAVAIL (no router on the
    wire -- the fib6 lookup fails); `bind` to the
    never-assigned `2001:db8::5` answers -EADDRNOTAVAIL;
    re-`bind` of the held ::1:9666 tuple answers
    -EADDRINUSE. Raw rc AND the decoded name print.
10. **tcp6dump/udp6dump** -- `/proc/net/tcp6` +
    `/proc/net/udp6` verbatim: the stack's own ledgers
    corroborate the :::9667 LISTEN row and the ::1:9668
    dgram row while the sockets are still open.
11. **done/verdict/rpl** -- the emit-after-check census
    (`w25v6 done if6=1 ll=1 lis=1 con=1 acp=1 apn=1 gsn=1
    gpn=1 io=1 wac=1 udp=1 wir=1 rf=1 ok=1`), the
    field-exact ok bitmap (`w25v6 verdict bm=0x1fffffff
    ok=1` -- 29 stages), then 24x parked recaps `w25v6 rpl
    bm=0x1fffffff ...` against the serial drain's
    interleaving, and pid1 parks on `pause()` forever.

## The wire side (SYNTHESIZED peer, test domain)

`vmm_smoke/src/linux_leg.rs` only ([DECISAO]-grade STOP
holds: zero kernel/src bytes).

- `W25V6_PEER` (fe80::2), `W25V6_PORT` (9566),
  `W25V6_REQ`/`W25V6_ANS` payload magics.
- `w25v6_cksum6()` -- the RFC 8200 pseudo-header fold:
  v6's UDP checksum is MANDATORY (a zero field is a drop,
  not a skip), so the fold is an accept check on the
  request AND a verify check on every emitted datagram
  before it stages into `pend`.
- `w25v6_na_pkt()` -- the NDP neighbor advertisement the
  peer answers a `W25V6_PEER` solicitation with: hop limit
  255 (RFC 4861's security check `ndisc_recv_na` enforces),
  S|O flags, target fe80::2, TLLA carrying `W21_GW_MAC`.
- `w25v6_udp6_pkt()` -- the answer datagram: src fe80::2 /
  dst the requester's learned link-local, sport 9566 /
  dport the request's sport, `W25V6-REPLY`+nonce.
- The dispatch arm is a new `0x86dd` branch at the end of
  `end_tx_frame`'s ethertype chain; the census line `w25v6
  done: nsq= nas= dad= rsq= udq= uda= udv= udb= udk= udf=
  unx=` prints after `w25dr done:` so every prior census
  stays byte-identical.
- The `v6_*` ledger: `nsq` solicitations for the peer,
  `nas` advertisements staged, `dad` guest DAD NS counted
  never answered, `rsq` router solicitations counted never
  answered (an RA would install ::/0 and collapse the
  -ENETUNREACH bound), `udq` well-formed datagram
  requests, `uda` answers staged, `udv` verify-folds
  clean, `udb`/`udk`/`udf` drops, `unx` the everything-
  else v6 bound (MLD hop-by-hop rides there).

## Deliberate non-answers

Two solicited traffic classes are counted and never
answered, by design: the guest's own DAD NS (answering it
is an NA claim on the guest's own tentative address -- it
would veto addrconf and no link-local would ever post) and
router solicitations (an RA would install a default route
and the `fec0::dead:1` connect would no longer refuse with
-ENETUNREACH). Both are bound-pin evidence in reverse: the
wire's discipline is what lets the refusal marks be real.

## What the carrier log proves

- `w25v6 ifup idx=<n> lo=1 eth=1 ok=1` -- both ifaces up.
- `w25v6 if6 lo ad=0000...0001 sc=0` -- ::1 in the kernel's
  own ledger, verbatim.
- `w25v6 ll ad=fe80::...` -- eth0's kernel-assigned
  link-local, not a persona constant.
- The ::1 stream session, both ends in-process:
  `w25v6 con rc=0 peer=::1 pt=9666`, `w25v6 gsn rc=0
  ad=::1 pt=<ephemeral>`, `w25v6 acp fd=<n> any=0 ad=::1
  pt=<ephemeral>`, `w25v6 apn rc=0 ad=::1 pt=<ephemeral>
  eq=1` (the accepted end's own getpeername == the
  connector's getsockname tuple), `w25v6 gpn rc=0
  ad=::1 pt=9666`, `w25v6 tx w=13 r=13 ok=1` /
  `w25v6 rx w=13 r=13 rxd=<hex> ok=1`, `w25v6 eco ok=1`,
  `w25v6 cls sd=0 cl=0`.
- The wildcard accept: `w25v6 wac fd=<n> any=1 ad=::1
  pt=<ephemeral> ok=1`.
- The ::1 datagram pair: `w25v6 utx rc=10 dst=::1
  pt=9668`, `w25v6 urx rc=10 ad=::1 pt=<ephemeral>`,
  `w25v6 udp ok=1`.
- The wire leg: `[vmm_smoke] w25v6 nsq` (the NS observed),
  `[vmm_smoke] w25v6 na staged`, `w25v6 wtx rc=10
  dst=fe80::2 pt=9566 sc=<idx>`, `[vmm_smoke] w25v6 udq`
  (request folded clean), `[vmm_smoke] w25v6 ans staged`,
  `w25v6 wrx rc=15 ad=fe80::2 pt=9566 sc=<idx>`,
  `w25v6 wck ok=1` -- magic + nonce + peer literal + scope
  all verified.
- The refusals: `w25v6 rf1 rc=-<n> en=<ENETUNREACH|
  EADDRNOTAVAIL> dst=fec0::dead:1 ok=1`, `w25v6 rf2
  rc=-99 en=EADDRNOTAVAIL ad=2001:db8::5 ok=1`, `w25v6 rf3
  rc=-98 en=EADDRINUSE ad=::1 pt=9666 ok=1`.
- The kernel's ledgers: `w25v6 tcp6dump begin` (the
  :::9667 LISTEN row `:25C3 ... 0A`) + `w25v6 udp6dump
  begin` (the ::1:9668 row `:25C4`).
- The censuses: `w25v6 done if6=1 ll=1 lis=1 con=1 acp=1
  apn=1 gsn=1 gpn=1 io=1 wac=1 udp=1 wir=1 rf=1 ok=1` +
  `w25v6 verdict bm=0x1fffffff ok=1`; wire-side the last
  `w25v6 done:` reads `nsq=1 nas=1 udq=1 uda=1 udv=1
  udb=0 udk=0 udf=0` with `dad`/`rsq`/`unx` the counted
  non-answers.

## Synthesized-vs-real naming

Every wire-emitted byte is **SYNTHESIZED** -- the leg
builds the NA and the reply datagram from constants plus
the learned guest link-local; packets cross the virtio
queues both directions but there is no real NIC. Every
guest-emitted byte is real, and the guest's IPv6 stack did
the actual work: addrconf posting the link-local, the NS
construction for NDP resolution, the mandatory checksum
fill on egress, the checksum validation on ingress, the
socket demux that landed the datagram, and the fib6
refusals that produced the verbatim errno names.

## Named residuals (out of scope, unexercised)

- TCP6 on the wire (only ::1 stream) -- the v6 wire leg is
  datagram-only; a v6 TCP session to a wire peer is a
  follow-on lane.
- Fragmented v6, extension headers other than the counted
  MLD hop-by-hop, AH/ESP, tunneling (sit/ip6tnl absent
  from the guest image), DHCPv6/SLAAC beyond the observed
  RS, multicast group joins beyond what the stack emits,
  source-address selection with multiple prefixes,
  prefix lifetimes/deprecated states.
- The `rf1` bound asserts -ENETUNREACH OR -EADDRNOTAVAIL --
  either is the fib6's verbatim refusal of an unreachable
  site-local; which one fires depends on autoconf state
  and is an honest either, not a pinned constant.
- jumbograms, IPV6_V6ONLY dual-stack binds, socket
  options (HOPLIMIT/PKTINFO/RECVERR), recvmmsg/sendmmsg.

## Verdict: PASS

Lane state: FIXED -- every pinned assertion on this lane's
territory is green against the committed evidence.

A guest AF_INET6 socket() bound ::1 and in6addr_any, a
real in-process loopback TCP6 session whose ACCEPTED
socket's getpeername matched the connector's getsockname
tuple with byte-exact full-duplex io, a ::1 UDP6 pair
echoed, the guest's own addrconf posted eth0's
link-local while the wire counted (but never answered)
DAD/RS traffic, a link-local UDP6 exchange ran
end-to-end to the disclosed synthesized peer with the
mandatory v6 checksum folded in both directions, and all
three refusal bounds returned their verbatim errno
names -- the first IPv6 path e2e in the guest.

## Denial-line provenance (corr-w25-ipv6)

The loader prov entry's cited denial line -- `staging
demand 160 exceeds declared span 3888..4047; denied` --
is witnessed verbatim by the committed sibling w25-sched
baseline log
`kernel/logs/w25-sched/baseline-denial-d160.host-smp1-m768.log`
(:216; the loader's own refusal of a demand-160 staging
against the pre-re-aim `limit: 4047` band, recorded on
the same measure this lane's re-aim cited). That log
landed on integration two minutes after this lane's
merge; this lane's own committed evidence set (carrier
log + `.cmd.txt` + lane sidecar + this doc + the
TRACK-U row) recorded no loader-emitted `staging
demand` line -- the lane's re-aimed carrier staged
cleanly and the denied run that produced the line was
never committed (the literal above is quoted here as
the citation's subject, not as a lane-produced denial
record). Recorded honestly per F-W25V6-REV-3.
