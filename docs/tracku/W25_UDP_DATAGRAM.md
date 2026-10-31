# w25-udp-datagram -- first UDP datagram exchange, e2e, checksum-verified both ways

Datagram leg dispatched on `feat/w25-udp-datagram` off
`origin/wave1/integration`. Every prior UDP touch was a
one-way probe: w22's DHCP discover (no reply needed), w23's
echo-datagram leg on :7, w24's DNS-53 stub and the w25tl
rendezvous knock -- the wire consumed datagrams but never
handed a checksum-clean REPLY back to a guest SOCK_DGRAM
socket. This lane is the full round trip: guest `sendto()`
of `W25UDQ` + a lane nonce to a synthesized peer, the peer's
`W25UD-REPLY` + nonce reply, guest `recvfrom()` -- with the
UDP checksum proven in BOTH directions.

## Checksum verification, both ways

- **Request direction** (guest -> wire): the persona's UDP
  checksum is real -- the guest kernel computes it over
  pseudo-header + datagram before the frame leaves. The
  wire's dispatch arm folds `w24_udp_cksum` over the arriving
  datagram BEFORE parsing the payload: a nonzero field that
  does not fold to zero drops counted (`udk`), a zero field
  is RFC 768's no-checksum (skipped, not dropped -- IPv4).
- **Reply direction** (wire -> guest): `w25ud_pkt` fills the
  reply's checksum over pseudo-header + datagram, then the
  arm verify-folds the EMITTED datagram (`== 0`) before it
  stages into `pend` (`udv` counts clean folds, `udf` counts
  fold failures -- a builder defect, never expected). On the
  guest side the kernel's UDP layer validates the checksum
  again on receipt: a corrupt datagram never reaches
  `recvfrom()`. The returned 15-byte reply IS the inbound
  verification.

## The exchange (answer-on-demand, causal order)

The persona's w25ud block does `socket(AF_INET, SOCK_DGRAM)`
-> `sendto()` a 10-byte request (`W25UDQ` + nonce
`0x25da1e05` BE32) to `10.0.2.2:9525` (`W25UD_PORT`).
`end_tx_frame` classifies the guest's own transmit frame --
the same doctrine as every other answer on this wire:
staged on observation, never by time -- folds the checksum,
matches the payload, extracts the source port + nonce, and
stages the 15-byte reply (`W25UD-REPLY` + nonce echoed,
BE32). The reply rides the very next RX drain; no timers.

## The wire side (synthesized PEER, test domain)

`vmm_smoke/src/linux_leg.rs` only ([DECISAO]-grade STOP
holds: zero kernel/src bytes).

- `W25UD_PORT`/`W25UD_REQ`/`W25UD_ANS` constants +
  `w25ud_pkt()` -- the reply builder: eth dst=guest-mac,
  IPv4 proto-17 src `W21_GW_IP` (10.0.2.2) dst=guest-ip,
  UDP sport 9525 -> dport the request's sport, `W25UD-REPLY`
  + nonce, checksum computed.
- The dispatch arm lives INSIDE the existing proto-17 gate
  (`f[23] == 17 && dst == W21_GW_IP`, `dport == W25UD_PORT`)
  beside the DNS-53 and w25tl-knock arms -- r_w24_dns_udp
  pins exactly one proto-17 arm.
- The `ud_*` ledger: `ud_q` well-formed requests, `ud_a`
  answers staged, `ud_v` clean verify-folds, `ud_b`
  malformed drops, `ud_k` bad-checksum drops, `ud_f`
  verify-fold failures. Printed as a THIRD census line
  `w25ud done:` so `w15net done:` and `w25tl done:` stay
  byte-identical.

## The guest side (real SOCK_DGRAM path)

The persona's `w25ud` block (`tools/linux-guest/src/
net-init.c`) runs after the w25tl listen leg:

1. `socket(AF_INET, SOCK_DGRAM)` + O_NONBLOCK.
2. `sendto` the 10-byte request -> `w25ud tx
   nonce=0x25da1e05 len=10 lport=<ephemeral>` +
   `w25ud req=<hex>` (the verbatim wire payload);
   `getsockname` names the stack's auto-bound ephemeral port
   -- the wire's `sport=` names the same endpoint.
3. `recvfrom_wait` (the recvfrom twin of recv_wait -- the
   tickless guest parks any kernel timed wait, so it
   yield-spins) -> `w25ud rx len=15
   peer=10.0.2.2:9525`.
4. Verify: len==15, `W25UD-REPLY` magic, nonce echoed
   byte-exact, peer tuple == 10.0.2.2:9525 ->
   `w25ud ans=<hex>` + `w25ud ans ok=1 peerok=1`.
5. Mid-exchange `/proc/net/udp` dump while the socket is
   still open -> `w25ud udpdump begin` + the socket's row
   (`00000000:<lport> st 07`) -- the guest stack's own
   accounting.
6. `close` -> `w25ud close rc=0`.
7. The guest stack's own counters: `/proc/net/snmp`
   Udp:InDatagrams/OutDatagrams across the block ->
   `w25ud snmp in=<n> out=<n>`, `w25ud udp-delta in=1
   out=1`.
8. `w25ud done`.

## What the carrier log proves

- **Request observed + folded**: `w25ud req
  nonce=0x25da1e05 sport=<lport>` -- the arm only runs past
  the checksum fold.
- **Reply staged**: `w25ud ans staged` -- emitted datagram
  verify-folded clean before staging.
- **recvfrom + peer tuple**: `w25ud rx len=15
  peer=10.0.2.2:9525` -- the datagram the guest stack
  delivered (already checksum-validated by the kernel) and
  the peer sockaddr the wire's packet carried.
- **Byte-exact verdict**: `w25ud ans=57323555442d5245504c59
  25da1e05` + `w25ud ans ok=1 peerok=1` -- the reply's
  payload verbatim, nonce bound to the request.
- **Guest-stack ledger**: the udpdump row for the ephemeral
  port + `w25ud udp-delta in=1 out=1` -- Udp InDatagrams /
  OutDatagrams counted exactly this exchange.
- **Census names the lane's counters**: the last `w25ud
  done:` line reads `udq=1 uda=1 udv=1 udb=0 udk=0 udf=0`.
- **No regression**: the serial w23 :7 session, the w24
  /w24 fetch, the w24mc pair, the DNS exchange, the w25b
  bulk stream, and the w25tl inbound session all ran clean
  in the same run (the served-session ledgers keep their
  own fields; both prior census lines are byte-identical).

## Synthesized-vs-real naming

Every wire-emitted byte is **SYNTHESIZED** -- the leg builds
the peer's reply from constants + the learned guest
endpoint; packets cross the virtio queues both directions
but there is no real NIC. Every guest-emitted byte is real,
and the guest's UDP stack did the actual work of this lane:
the route lookup, the source port auto-bind, the request's
checksum fill, the reply's checksum validation, the socket
demux that landed the datagram on the right fd, and the
recvfrom peer-tuple report.

## Named residuals (out of scope, unexercised)

- One request/answer pair -- the wire answers every
  well-formed request to :9525, but the persona sends
  exactly one; fragmentation, multi-datagram bursts, and
  ICMP error surfacing stay unproven.
- The zero-checksum (RFC 768 no-checksum) path is wired but
  unexercised -- the guest always emits a real checksum;
  `udk`/`udb` drop counters are asserted zero because no
  malformed datagram was ever offered.
- `recvfrom_wait` bound is 10 s guest-time; a real NIC's
  latency variation is not modeled (same bound as every
  prior lane's waits).

## Verdict: PASS

Lane state: FIXED -- every pinned assertion on this lane's
territory is green against the committed evidence.

A guest SOCK_DGRAM sendto() crossed the virtio wire, the
synthesized peer folded its checksum and answered with the
nonce-bound reply verify-folded clean, and the guest's UDP
stack delivered it to recvfrom() checksum-validated with
the peer tuple -- the first UDP datagram exchange e2e,
verified in both directions.
