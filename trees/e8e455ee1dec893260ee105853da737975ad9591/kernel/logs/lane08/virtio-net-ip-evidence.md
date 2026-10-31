# Lane 08 — virtio-net round 3: honest IP-layer loop under SLIRP

Status: the kernel virtio-net driver now closes a real IP loop on QEMU
user networking — the DHCPOFFER reply is parsed for the offered
yiaddr + gateway, a fully-checksummed ICMPv4 echo-request is
transmitted to that gateway, and the echo-REPLY is validated
(type=0, our echo id, folding ICMP checksum, src ip == offered gw).
First genuine ping round-trip: "frames moved" → "IP works".

Gate row `virtio-net`: **PASS 20/20 ordered markers** (advisory row).

## What changed

- `virtio/net.rs` (pure, host-testable — no new `unsafe`):
  - `ipv4_header()` — shared rx validator: ethtype 0x0800, ver=4,
    ihl≥5, in-bounds total_len, and the header checksum must fold to
    zero. Any L4 parser that skips this accepts corrupt frames.
  - `parse_dhcp_offer()` — UDP 67→68, BOOTP op=2 (BOOTREPLY), xid must
    equal `DHCP_XID` (the DISCOVER's transaction id), nonzero yiaddr.
    Gateway resolution: DHCP option 3 (router) → nonzero siaddr → the
    packet's own IP source. Option 53, when present, must say OFFER(2)
    — a NAK is refused. A cookie-less bare BOOTP reply still parses
    (older SLIRP shape).
  - `parse_arp()` / `build_arp_reply()` — the ARP reply yields the
    observed gateway MAC (`oper=2, spa=10.0.2.2` → `gw_mac = sha`);
    an ARP *request* aimed at our address queues a real unicast reply
    so SLIRP can resolve us even when its cache missed our probe.
  - `build_icmp_echo_request()` — complete eth+IPv4+ICMP frame, real
    `ip_checksum` on both the IPv4 header and the ICMP message,
    id=`ICMP_ECHO_ID` (0x5608), seq passed in, 32-byte payload (frame
    ≥ the 60-byte ethernet minimum).
  - `parse_icmp_echo_reply()` — IPv4 proto 1, ICMP type=0 code=0, id
    match, and the whole ICMP message (bounded by IP total length)
    checksums to zero; returns src_ip/seq/ttl for the caller to gate
    on `src == offered gw`.
  - `SLIRP_GATEWAY_MAC = 52:55:0a:00:02:02` — documented fallback only;
    the observed ARP-reply MAC wins when seen.
  - `TX_SLOT_*` — four non-overlapping tx payload slots (ARP req 0x000,
    DHCP 0x200, ARP reply 0x340, ICMP 0x380) inside the existing 1 KiB
    tx region; layout asserted by `tx_slots_fit_region`.
- `virtio/net_boot.rs`: the rx poll became a bounded exchange loop.
  Every used elem is parsed and its buffer is **reposted** to the avail
  ring (the echo reply needs somewhere to land after ARP+OFFER ate the
  first posts; also lets an ARP probe arrive late). Two small helpers
  (`tx_submit` publishes hdr+frame+desc+avail bump; `rx_repost`
  re-arms a consumed buffer). The ICMP tx fires the moment the offer
  names endpoints; each new completion *or* new tx re-arms
  `RX_DRAIN_ITERS` — the same drain-window discipline as round-2, never
  a full-ring wait. Fail-closed verdicts print `[NET] dhcp SKIP
  reason=no-offer` / `[NET] icmp SKIP reason=no-echo-reply` — strings
  that deliberately avoid the gated substrings, so a missing proof
  stalls the marker chain instead of false-passing.
- `tools/ci-boot-smoke.ps1`: `virtio-net` marker profile extended
  `... irq wake path live → dhcp offer ip= → icmp echo-reply from= →
  rx n=` (rx summary stays last); row notes updated. `storage-d3`,
  `default` and every other profile are byte-identical.
- `kernel/tests/r01a-host/src/virtio_net.rs`: +9 tests — offer parse
  incl. router/siaddr/ip-src fallbacks, xid/NAK/bad-checksum refusals,
  ICMP request wire bytes + self-verifying checksums, reply round-trip
  + type/id/checksum/truncation refusals, ARP reply builder + request/
  reply parse, tx-slot geometry.

## QEMU virtio-net evidence

`target/ci/profile-virtio-net/boot-smoke.serial.log` (copied to
`virtio-net-ip.serial.log`; gate output `virtio-net-ip.gate.txt`):

```
[NET] device found bdf=0000:00:03.0 vendor=1af4 device=1041
[NET] virtio-pci transport initialized
[NET] broker MMIO grant issued base=0x8000004000 len=0x10000
[NET] broker MMIO grant issued (msix) bar=1 base=0x81042000 len=0x1000
[NET] dma window hpa=0xc988000 iova=0x60000000 len=0x4000
[NET] virtio-net found mac=52:54:00:12:34:56
[NET] virtio msix armed entry=0 vector=44 irq_token=12 table_bar=1
[NET] device status DRIVER_OK queues=2 size=8
[NET] link status=1
[NET] rx buffers posted n=4
[NET] tx ok used=2
[NET] irq wake path live vector=44 irq_token=12 count=1
[NET] arp reply rx gw-mac=52:55:0a:00:02:02
[NET] dhcp offer ip=10.0.2.15 gw=10.0.2.2
[NET] icmp echo-request tx ip=10.0.2.15->10.0.2.2 seq=1 dst-mac-src=arp-reply
[NET] icmp echo-reply from=10.0.2.2 seq=1 ttl=255
[NET] rx n=3 proto=0x0806 id=0 len=76 b0=0000
```

Reading the proof:

- `dhcp offer ip=10.0.2.15 gw=10.0.2.2` — exactly SLIRP's promised
  lease/router; the parser required BOOTREPLY + our xid + nonzero
  yiaddr before printing it.
- `icmp echo-reply from=10.0.2.2 seq=1 ttl=255` — SLIRP's answer to a
  real on-wire ping: src == offered gw (validated), seq=1 echoed, ttl
  255 is SLIRP's synthetic-reply TTL. This is the first IP round-trip
  the OS has ever completed.
- `dst-mac-src=arp-reply` — the echo request's destination MAC came
  from the *observed* ARP reply, not the fallback constant (both happen
  to be 52:55:0a:00:02:02 — the honest path was exercised).
- `rx n=3` — ARP reply + DHCPOFFER + ICMP reply, three completions out
  of four posted buffers (reposts kept the pool open).
- No SLIRP ARP probe for our address this run (its cache hit from our
  original probe + DISCOVER) — the `arp reply tx` path is implemented
  and host-tested but did not fire on the wire.
- Boot continues cleanly: `[PHASE3] iommu self-test` + userland
  follow immediately after the summary line.

## Regressions / negative evidence

- `storage-d3`: **PASS 33/33** (blocking row — net code is
  `virtio-net`-gated; blk path untouched).
- `default`: **PASS 11/11**.
- Host suite `kernel/tests/r01a-host`: **1993 passed / 0 failed /
  19 ignored** (+9 over round-2's 1984).
- Kernel check `-p veridian-kernel --features virtio-net`
  (nightly-2026-09-02, build-std): clean — no new warnings.
- Fail-closed shapes: absent device still prints `[NET] virtio-net
  device not present: SKIP`; a missing OFFER prints `[NET] dhcp SKIP
  reason=no-offer`, a missing reply `[NET] icmp SKIP reason=
  no-echo-reply` — neither contains a gated substring, so the profile
  stalls honestly.

## Limitations (honest)

- One ping, one lease: there is no DHCP REQUEST/ACK — SLIRP's OFFER is
  unconditional, so the "lease" is asserted-by-usage (src ip = yiaddr),
  not negotiated. Enough for a proof; not a DHCP client.
- The ARP-answer path is exercised in host tests only this run — SLIRP
  already held our MAC. It exists for the case the cache misses, not as
  observed evidence.
- gw MAC fallback: if SLIRP's ARP reply never landed, the tx would use
  the hard-coded 52:55:0a:00:02:02 (documented SLIRP constant) — this
  run took the observed path (`dst-mac-src=arp-reply`).
- TTL/id/seq are printed but not range-asserted; seq is proven echoed
  (request seq=1 → reply seq=1).
- rx frame staging caps parse at 1024 B — a jumbo OFFER would still
  extract yiaddr/gw (those live early in the packet) but could miss a
  late router option; siaddr/ip-src fallbacks cover it.
- Interrupt evidence is unchanged from round-2 (dispatch counter +
  marker; no ring-3 consumer exists). `count=1` is a floor.
