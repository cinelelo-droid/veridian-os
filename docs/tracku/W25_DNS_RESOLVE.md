# w25-dns-resolve -- first real DNS resolution e2e from the guest

Implementation lane on `feat/w25-dns-resolve` off
`wave1/integration` (tip `df6378989`). Goal: the first REAL
name resolution end to end -- not a hand-built wire query
(w24-dns-udp already proved that path byte-for-byte), but the
guest's own resolver: `getaddrinfo()` through nsswitch on the
packed `/etc/resolv.conf`, a real RFC 1035 query out a real
SOCK_DGRAM socket to the wire's synthesized nameserver at
10.0.2.2:53, the libc resolver's own parse of the answer, and
a live `connect()` to the resolved address proving the value
flows into a real socket call. Peer wire SYNTHESIZED, named
as such -- the same doctrine as w23-tcp (:7) and w24-dns-udp
(:53): every wire-emitted byte is built in-model, a faithful
peer, never loopback. All work is model-side +
guest-observable; zero kernel/src + shared + libveridian
bytes; init touched only at the loader.rs stage_span re-aim.

## Mechanism

Model side (`vmm_smoke/src/linux_leg.rs`, the
answer-on-demand wire every net lane rides):

- The existing `end_tx_frame` arm for IPv4 proto-17 to
  `W21_GW_IP`:`W24_DNS_PORT` (53) is unchanged in dispatch --
  the single pinned `dport == W24_DNS_PORT` arm still parses
  header + question the same way (stored-name-field walk,
  checksum fold on nonzero UDP checksum, malformed/bad-sum
  drops counted `dnb`/`dnk`).
- What changed: the question's dotted name now decodes
  UNCONDITIONALLY (it used to decode only inside the
  `dns_q <= 8` print gate) and keys a zone select --
  `W25_DNS_NAME` (`w25dr.test`) serves `W25_DNS_ADDR`, every
  other name keeps `W24_DNS_ADDR` (10.0.2.66). The lane
  record's RDATA is `W21_GW_IP` itself (10.0.2.2) so the
  resolved value lands on a live TCP peer -- the wire's :7
  synthesized echo endpoint -- for the connect() proof.
- `w24_dns_pkt` takes the caller's `rd: &[u8; 4]` zone
  selection. The pinned `copy_from_slice(&W24_DNS_ADDR)`
  literal stays (the w24 gate's pins hold verbatim); the
  selected record overwrites it -- for the w24 name the
  overwrite writes the same bytes, so the w24 answer shape is
  preserved exactly.
- Verbatim wire evidence: `w25dr qry=<hex>` prints the
  received datagram's DNS payload (header + question -- the
  query's id and the qname label walk in the wire log);
  `w25dr ans=<hex> rd=10.0.2.2` prints the emitted response's
  DNS message (matching id, flags QR|AA|RD|RA, question
  verbatim, the A answer `c00c` NAME pointer, TTL 60, RDLENGTH
  4, RDATA 0a000202).
- Ledger fields `dr_q`/`dr_a`/`dr_o` on the wire's census
  struct count well-formed queries for the lane's name, staged
  lane-record answers, and staged non-A answers for it; the
  `w25dr done: drq= dra= dro=` line lands after `w25ud done:`
  so every sibling census stays byte-identical. A clean run
  reads `drq=1 dra=1 dro=0`.

Guest side (`tools/linux-guest/src/w25-dns-init.c`, a
glibc `-static -O2` persona packed by
`tools/linux-guest/pack-w25-dns-initramfs.sh` -- the archive
carries /init plus the resolver's real config: `/etc/resolv.conf`
(`nameserver 10.0.2.2`), `/etc/nsswitch.conf` (`hosts: files
dns`), `/etc/hosts` (localhost only, so the lane's name always
falls through to the wire)):

- Bring-up is the proven net-init shape: mounts, SIOCGIFINDEX
  yield-spin, SIOCSIFADDR 10.0.2.15/24, SIOCSIFFLAGS up -- the
  ioctl-level path every net persona rides (kernel blocking
  waits park pid1 forever under the no-tick carrier).
- `w25dr resolv ns=10.0.2.2 ok=1` reads the packed
  resolv.conf back and names the nameserver the resolver is
  about to dial -- the config IS the packed file, printed
  honestly.
- `getaddrinfo("w25dr.test", "7", {AF_INET, SOCK_STREAM})` runs
  the real chain: nsswitch `files` misses (the packed hosts
  holds only localhost), `dns` res_ninit opens resolv.conf,
  and glibc's resolver composes and sends the wire query on a
  SOCK_DGRAM socket (id, RD flags, QD=1 `w25dr.test` A IN, no
  additional records -- the option-less resolv.conf emits
  neither AD nor an OPT RR). Since glibc 2.34 nss_dns lives
  inside libc.a,
  the statically linked getaddrinfo emits the real query --
  verified on the build host under strace (resolv.conf open ->
  SOCK_DGRAM connect :53 -> sendto -> poll -> recvfrom).
- `w25dr gai name=w25dr.test svc=7 rc=0` is the parse proof:
  the libc resolver validated the response (id echo, question
  echo, QR/RCODE, the A record) and built the sockaddr.
  `w25dr ai0=10.0.2.2:7` enumerates it; `w25dr
  resolved=10.0.2.2 port=7 nai=1` prints the resolved value
  the resolver returned -- read out of `ai_addr`, never
  asserted from a constant.
- LIVE USE: `socket(res->ai_family, res->ai_socktype,
  res->ai_protocol)` + `connect(res->ai_addr, res->ai_addrlen)`
  (O_NONBLOCK + `wait_fd` POLLOUT yield-spin + SO_ERROR) puts
  the resolved sockaddr into a real socket call; the wire's
  :7 peer answers as the w23 peer -- `w25dr conn pr=1 err=0`,
  `w25dr send rc=18` (`"w25dr resolve use\n"`), `w25dr recv
  rc=23` + `w25dr rxd=<hex>` (the peer's `veridian w23 tcp
  reply\n` verbatim), `w25dr echo ok=1`, then
  shutdown/recv-FIN/close (`w25dr shutw`/`w25dr eof`/`w25dr
  close rc=0`) and a `/proc/net/tcp` post-session dump.
- `w25dr done gai=1 conn=1 echo=1 ok=1` emits AFTER every rc
  check -- the emit-after-check class; each field derives
  from the stage's own success path, a stage that never ran
  counts 0 in its own field, never a fabricated mark.
- MARK HYGIENE: the leg stages every prior lane's shell
  scripts into UART RX byte-wise (uart_rx.queue_staged);
  this initramfs ships no shell, so the typed bytes only
  round-tripped through the tty line discipline's ECHO and
  wove into marks mid-line (run 2: all garbled). The
  persona clears ECHO|ECHONL on /dev/console + /dev/ttyS0
  before its first mark, then re-emits the verdict as a
  compact `w25dr rpl grc=0 gai=1 conn=1 echo=1 ok=1
  rd=10.0.2.2 nai=1` recap 24x on a ~250ms cadence in the
  tail before the park -- verbatim copies through the
  census window.
  The park itself is pause() (the w19/w25 persona
  convention): a yield-spin emits a user exit per step and
  starves the leg's post-userspace 8192-kernel-exit bound
  forever, so the teardown census never fires.

## Evidence

Carrier `kernel/logs/w25-dns-resolve/carrier-release.host-smp1-m768.log`
(VERDICT PASS): guest bring-up marks (`w25dr init begin` ->
`w25dr mounts=0` -> `w25dr netinit ifup` -> `w25dr resolv
ns=10.0.2.2 ok=1`), then the wire's `[vmm_smoke] w25dr qry=`
hex carrying the glibc-composed query (id + `05 "w25dr" 04
"test" 00` verbatim), `[vmm_smoke] w24 dns qry id=... name=
w25dr.test` + `[vmm_smoke] w25dr ans=<hex> rd=10.0.2.2`
staging the answer, then the guest's parse marks (`w25dr gai
... rc=0`, `w25dr resolved=10.0.2.2 port=7 nai=1`) and the
live-use session (`w25dr conn pr=1 err=0` -> send/recv/echo
ok=1 -> close -> tcpdump), closing on `w25dr done gai=1
conn=1 echo=1 ok=1` and the wire census `w25dr done: drq=1
dra=1 dro=0`. The :7 session census on the last `w15net
done:` line corroborates (tsy>=1 sya>=1 tes>=1 tdt>=1 trp>=1
tux=0 tcb=0).

stage_span: FEATURED union ELF (agent.ld, `--features
w22-virtio-console`) re-measured on this tree -- 138 PT_LOAD
pages (113+14+11) + 16 stack + DDENV = demand 155; the
`limit: 4043` band holds inside fence headroom 4043..4096
(the lane's census arms + prints fit inside the existing
band). Unioned onto the posix-timer tip the merged tree
re-measures 140 PT_LOAD pages (115+14+11), demand 157 ->
`limit: 4045` HELD (the w25dr arms fit inside the first
LOAD's 115th page; union supersession re-derived at merge,
lane measure recorded verbatim).

## Not exercised (the resolver surface's negative space)

Named so the next lane does not inherit the gap
invisibly -- the proof covers one A query for one
fabricated name against one synthesized zone entry; the
unexercised resolver surface, verbatim:

* AAAA / AF_UNSPEC dual-query -- this lane's hints are
  {AF_INET, SOCK_STREAM}; the two-question v4+v6 path
  (parallel A + AAAA, answer ordering, AI_ADDRCONFIG
  filtering) is unrun.
* NXDOMAIN / NODATA negative answers -- the zone only
  ever serves the lane's own record; a name-error or
  no-data answer through the libc parser is unrun.
* TC-bit truncation and the retry to TCP -- a truncated
  UDP answer's fall-over to a SOCK_STREAM query is
  unrun.
* Retransmission / timeout -- a lost or late answer's
  resend cadence and the resolver's give-up path are
  unrun (the wire answers the first query).
* EDNS0 -- OPT-RR queries (payload-size negotiation,
  the DNSSEC DO bit, larger-than-512 answers) are
  unemitted and unparsed.
* Multiple nameservers / failover -- the packed
  resolv.conf carries one `nameserver`; second-NS
  failover and the `rotate`/`timeout`/`attempts`
  options are unrun.
* Search-list expansion -- the lane name is queried
  verbatim; `search`/`ndots` suffix walks are unrun.
* CNAME chase -- an answer whose first record is a
  CNAME needing a follow-up walk is unrun.
* Multi-answer records -- ANCOUNT > 1 (round-robin or
  mixed families) is unrun; this run's answer is
  singleton.
* getaddrinfo hint variants -- no-hints, AF_UNSPEC, a
  non-numeric service (the services.db lookup), and
  AI_ADDRCONFIG are unrun; this lane's hints are
  {AF_INET, SOCK_STREAM} with numeric "7".

## Pins

`kernel/tests/r01a-host/src/r_w25_dns_resolve.rs` (11 tests):
machinery needles + w24-pin preservation asserts (one dport
arm, one `w24_dns_pkt(&gmac` call site, both literal writes
present), persona/pack needles, verbatim carrier proof +
wire-internal/same-stream/causal ordering, census field
asserts (drq=1 dra=1 dro=0) + print-count cross-checks (qry
emits == drq, ans emits == dra -- zero fabricated marks),
resolved==served-RDATA + live-use ledger, emit-after-check
source ordering (dr_* increments behind their success
branches, the guest census after its rc checks), docs,
sidecar, bookkeeping, stage_span, zero-frozen-bytes scope.
