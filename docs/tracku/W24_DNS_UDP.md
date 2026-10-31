# w24-dns-udp -- real DNS query e2e over virtio_net (UDP :53)

Successor lane dispatched on `feat/w24-dns-udp` off
`wave1/integration` (tip `d0041fc3b`). Goal: prove the first UDP
exchange end to end -- the guest composes a real RFC 1035 DNS
query (proper header, question section, the name `w24dns.test`)
on a SOCK_DGRAM socket to the synthesized peer's :53, the wire's
nameserver answers with a spec-valid DNS response (matching ID,
one A answer), and the guest parses the answer and prints the
resolved address. UDP on this wire was only ever exercised as
unanswered *send* probes (w19/w21 sent datagrams to :9 that no
arm answered); ARP and ICMP rx proved at w21, TCP sessions at
w23/w24 -- the full UDP query->response->parse cycle was the
untested e2e. All work is model-side + guest-observable; zero
kernel/src + shared bytes.

## Mechanism

Model side (`vmm_smoke/src/linux_leg.rs`, the same
answer-on-demand wire every net lane rides):

- A new `end_tx_frame` arm classifies IPv4 proto-17 frames to
  `W21_GW_IP`:`W24_DNS_PORT` (53). The UDP checksum field folds
  to zero when nonzero (RFC 768: a zero field means no checksum
  -- skipped, not a drop). Only datagrams on the DNS port parse
  as DNS -- the persona's earlier :9 send probes still answer
  nothing by design.
- The DNS parse validates a >=12-byte message and walks the
  first question's *stored* name field: label bytes < 0x40 to a
  0 byte, or a 0xC0 pointer ending the field on its second
  byte; anything else (label bytes >= 0x40 that are not
  pointers, runs past the datagram end, QDCOUNT 0, or a
  question too large for the wire's 256-byte packet shape) is
  malformed -- `dns_b` counted, no answer staged.
- `w24_dns_pkt` composes the spec-valid response: ID echoed,
  flags QR|AA|RA (RD echoes the query's), QDCOUNT 1 with the
  question section copied verbatim, and for QTYPE A one answer
  RR -- `NAME` the 0xC00C compression pointer into the
  question's name field, CLASS IN, `W24_DNS_TTL` (60), RDATA
  `W24_DNS_ADDR` (10.0.2.66 -- a staged host inside the
  10.0.2.0/24 net so the resolved address reads lane-clean).
  A non-A QTYPE gets an honest ANCOUNT-0 answer (ANCOUNT 0,
  question still echoed). `w24_udp_cksum` fills the datagram
  checksum -- the `w23_tcp_cksum` fold with protocol 17 in the
  pseudo-header (this wire offers MAC|STATUS only, no csum
  offload: full checksums both ways are mandatory).
- The answer stages into `pend` exactly like the ARP/ICMP/TCP
  answers, drains through `rx_len`/`rx_fill` one packet per
  chain into guest-posted rxq buffers, and `w14_deliver` raises
  the MSI-X queue interrupt -- the virtio rx path itself was
  already proven by the prior lanes' staged answers.
- Ledger on the `w15net done:` census line: `dnq` well-formed
  queries observed, `dna` A-record answers staged, `dno` non-A
  empty answers, `dnb` malformed drops, `dnk` checksum drops.
  A clean exchange reads `dnq=1 dna=1 dno=0 dnb=0 dnk=0`.

Guest side (`tools/linux-guest/src/net-init.c`; packed by
`pack-net-initramfs.sh` into the standalone net-init
initramfs):

- A fresh `socket(AF_INET, SOCK_DGRAM, 0)` (O_NONBLOCK, like
  every socket this persona opens -- kernel blocking waits park
  forever under the no-tick carrier).
- The composed 29-byte query: ID 0x2407, flags RD, QDCOUNT 1,
  QNAME `06 "w24dns" 04 "test" 00`, QTYPE A, QCLASS IN -- sent
  via `sendto` to 10.0.2.2:53; `w24 dns tx` + `w24 dns qry=<hex>`
  print the query and its own wire bytes verbatim.
- `recv_wait` (yield-spin recv, 10 s bound) takes the response;
  the guest verifies ID echo, QR set, RCODE 0, ANCOUNT >= 1,
  skips the question section and the answer's name field with
  the shared `dns_name_end` walk, then reads the first RR's
  TYPE/CLASS/TTL/RDLENGTH and requires TYPE A, CLASS IN,
  RDLENGTH 4 before printing `w24 dns resolved=10.0.2.66
  ttl=60` -- the resolved address parsed from RDATA, not
  asserted from a constant.
- `w24 dns done ok=%d` is the verdict mark. All persona marks
  ride `com1_raw` (raw PIO 0x3f8) first -- the standing serial
  lesson that guest ttyS0 stops landing post-earlycon.

## Evidence

Canonical run: `kernel/logs/w24-dns-udp/carrier-release.host-smp1-m768.log`
(see the sidecar `kernel/logs/solo-integration/w24-dns-udp.cmd.txt`
for runner/verdict/sha256 + the paired-suite EXPECTED-RED
classification).

Verbatim landmarks on the wire:

- `veridian-ldd guest: w24 dns tx name=w24dns.test id=0x2407
  len=29 rc=29` + `w24 dns qry=24070100000100000000000006
  773234646e7304746573740000010001` -- the composed query and
  its bytes on the wire.
- `[vmm_smoke] w24 dns qry id=0x2407 sport=<ephemeral> qtype=1
  name=w24dns.test` + `[vmm_smoke] w24 dns ans staged` -- the
  wire-side parse announce and the answer stage.
- `veridian-ldd guest: w24 dns rx len=45 id=0x2407
  flags=0x8580 qd=1 an=1` + `w24 dns rrh=<hex>` -- the
  response message arrived through virtio rx (a DGRAM recv
  strips IP+UDP: rb is the 45-byte DNS message itself).
- `veridian-ldd guest: w24 dns resolved=10.0.2.66 ttl=60` +
  `w24 dns done ok=1` -- the guest parsed the A record and
  printed the resolved address; the exchange closed clean.
- Closing census `w15net done: ... dnq=1 dna=1 dno=0 dnb=0
  dnk=0` -- one query parsed, one answer staged, zero drops;
  the :9 send probes stay uncounted (not DNS traffic).

## Bounds named honestly

- The arm answers only `W24_DNS_PORT`; UDP to other ports gets
  nothing (the :9 probes' standing silence is intentional --
  an ICMP port-unreachable answer is a separate feature).
- The answer gate keys on QTYPE alone -- QCLASS is never
  parsed, so a question of any class receives the same answer
  set: a QTYPE=A QCLASS!=IN question still gets the CLASS-IN
  A answer (the wire serves the IN class only).
- A question whose response would exceed the wire's 256-byte
  packet shape drops counted as `dns_b` -- the lane's named
  bound, never a fabricated answer.
- DNS over TCP, additional-section records, and multi-question
  messages are out of scope; a non-A QTYPE receives the honest
  ANCOUNT-0 response a real authoritative server would serve.
