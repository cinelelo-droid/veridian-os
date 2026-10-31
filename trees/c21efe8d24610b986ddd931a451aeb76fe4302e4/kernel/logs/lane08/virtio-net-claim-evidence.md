# lane-08 virtio-net ring-3 claim — gate evidence

The `netd` seam, round-5: virtio-net leaves the kernel-only domain and is
delivered to a ring-3 claimer through the **same broker/handoff mechanism
virtio-blk already uses** — `VIRTIO_DEVICES` registration, an authorized
IOMMU domain, a fixed G3 DMA window, and `SYS_VIRTIO_BIND` cap delivery.
No new handoff mechanism was introduced.

## What a claim looks like (mechanism mirror of blk)

1. `kernel/src/virtio/net_boot.rs` — after PCI discovery + transport init,
   the net BDF (00:03.0, vendor 0x1af4 / device 0x1041) is registered via
   `handoff::register_device` with a broker MMIO grant, a net-specific
   `DmaDomainAuthority<16>` table authority (identity 1af4:1041,
   domain/attachment ids 2/2), and `authorize_range` on the fixed claimer
   window `G3_DMA_VADDR_BASE..+G3_DMA_WINDOW_LEN` (0x4002_0000, 4 KiB).
   `set_iommu_domain` attaches the authorized domain; the kernel
   boot-path window + armed-queue state is recorded so a later claimer's
   reset retires it lawfully.
2. `init/src/loader.rs::spawn_net_claimer` — scans bind handles
   `0..MAX_VIRTIO_BIND_HANDLES`; blk's handle 0 refuses (already claimed,
   `broker handoff rejected capability bind`), net's handle 1 mints a
   `VirtioDevice` cap (READ|WRITE|GRANT|REVOKE) into the claimer's CSpace.
3. `crates/virtio-net-claimer` (`#![no_std]`/`#![no_main]`, agent.ld
   `.g3_dma` NOLOAD at 0x4002_0000) — resets the kernel-programmed state
   (`SYS_VIRTIO_SET_STATUS 0` → `device_reset` retires recorded window +
   queues), re-negotiates ACK→DRIVER→FEATURES_OK with the net widened
   feature mask (MAC|STATUS on top of VERSION_1|IOMMU_PLATFORM), maps the
   G3 window (`SYS_VIRTIO_DMA_MAP`), arms both split rings
   (`SYS_VIRTIO_SETUP_QUEUE`), reads MAC + link status via the new
   `SYS_VIRTIO_READ_CFG` (verb 75) device-config window, posts an rx
   descriptor, builds + posts an ARP who-has-10.0.2.2 frame
   (`SYS_VIRTIO_NOTIFY`), polls used rings, then release-resets so the
   entry is re-issuable to a future netd.

## The dma-map fix this round

First claim attempt stalled at `[NETC] FAIL reason=dma-map`: the
claimer's `SYS_VIRTIO_DMA_MAP` was refused because `map_iova` gates on
the **domain's** bound authority — and `build_net_authority` only carried
`NET_DMA_IOVA_BASE..+LEN` (the kernel boot window at 0x6000_0000). Unlike
blk (single-owner domain = claimer window only), the net domain serves
two owners over the lifecycle, so it now authorizes BOTH ranges at
domain-open time:

    [D1] VT-d leaf iova=0x40020000 hpa=0x8009000 pte=0x8009003
        <- claimer window programmed into domain 2's SLPT
    [IOMMU] flush_iotlb: issuing hardware invalidation
        <- claimer reset unmapped kernel window; release-reset unmaps G3

## Gate run (virtio-net-claim.serial.log / .gate.txt / .result.json)

    powershell -NoProfile -File tools\ci-boot-smoke.ps1
        -Profile virtio-net-claim -QemuTimeoutSec 600 -NoLock

Row `virtio-net-claim` (advisory): KernelFeatures=virtio-net, -StorageD1
stages virtio_net_claimer.elf alongside virtio_blk_driver.elf +
vfs_server.elf; QEMU q35 + intel-iommu + virtio-blk + SLIRP + virtio-net.

Verdict: **PASS, 30/30 ordered markers**; build 10.2s + boot 154.5s.

Key serial lines (verbatim, in order):

    [NET] handoff registered handle=1 bdf=0000:00:03.0
    [NET] dma window hpa=0xc91c000 iova=0x60000000 len=0x4000
    [NET] virtio-net found mac=52:54:00:12:34:56
    [NET] virtio msix armed entry=0 vector=44 irq_token=12
    [NET] device status DRIVER_OK queues=2 size=8
    [NET] dhcp offer ip=10.0.2.15 gw=10.0.2.2
    [NET] icmp echo-reply from=10.0.2.2 seq=1 ttl=255
    [NET] dns response rcode=0 ancount=2 qd=1 txid=0x5308 from=10.0.2.3
    ... (kernel fallback chain completed BEFORE the claimer ran)
    [init] Found and spawning 'virtio_net_claimer.elf' ...
    [INIT] agent virtio_net_claimer spawned
    [NETC] claim ok
    [NETC] queues armed n=2 size=8
    [NETC] mac=52:54:00:12:34:56        <- same MAC, via ring-3 READ_CFG
    [NETC] link status=1
    [NETC] tx posted desc=0 len=54      <- ARP who-has 10.0.2.2
    [NETC] tx consumed used=1 len=0     <- device-owned TX completion
    [NETC] rx frame proto=0x0806 len=76 <- SLIRP ARP reply on ring-3 RX
    [NETC] released

Claim-vs-fallback ordering: the kernel path completes its DHCP/ICMP/DNS
round-trip first (boot-time owner), then the claimer binds, resets,
re-programs, and drives one real TX/RX exchange through the authorized
domain. `rx frame` is deliberately NOT a gate marker (SLIRP latency) —
it is honest side evidence that happened to arrive.

Fail-closed properties exercised in-run: blk bind on already-claimed
handle 0 refused (`capability handoff FAIL reason=broker handoff
rejected capability bind`), mint-once latch intact; release reset leaves
the entry re-issuable (release arm, not tombstone).

## Host tests

    RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml

r01a-host suite: 2150 passed / 0 failed / 19 ignored.
Net claim coverage (8 focused tests, kernel/src/virtio/handoff tests +
claim-mod): net registration + minting, feature-mask split
(net MAC|STATUS vs transport-only for non-net), device_cfg bounds +
blk-has-no-config rejection, authorized G3 range, reset retiring
kernel-programmed queue/window state, dead-claimer release and
reissuability (generation-exact CSpace ownership).

## What remains for a real `netd` (explicitly out of scope)

- **Continuous packet loop**: the claimer is a one-shot proof (one ARP
  exchange, bounded used-ring polls, then release). A netd needs a
  notify/wait endpoint fed by `irq_token=12` (vector 44 is already
  MSI-X-armed), descriptor lifecycles (free-running rx refill, tx
  reclaim), and multi-descriptor chains.
- **Ring-3 ARP/IP/UDP/TCP**: the claimer fabricates one ARP frame; a netd
  needs its own ARP cache, IPv4 stack, DHCP client (or static config),
  checksums/offload negotiation (currently refused), and a socket API
  over IPC.
- **Service integration**: registry registration, policy for which
  clients may open sockets, graceful handback of the device, and a
  story for the kernel fallback when netd dies mid-connection (the
  owner-death sweep already tombstones/revokes driven entries —
  re-attach/re-negotiation logic on the kernel side is not built).
- **Gate promotion**: `virtio-net-claim` is Advisory=1; promote to
  blocking after consecutive greens (same discipline as
  storage-d2/d3/virtio-net rows).

## Honest limitations / flakes observed

- Two gate runs flaked in the **init spawn phase** (upstream of the
  claimer): once a ~270s stall inside the l07-svc IPC-timeout test, once
  a guest exit (-no-reboot) during llm_agent spawn. Both pre-date this
  round's code path; the net claim markers were never reached in either.
- `[SYSCALL] SYS_PROCESS_EXIT: cspace destroy: cspace still owns a TCB
  object (A3 ordering)` after `[NETC] released` — cosmetic ordering
  warning in the agent-exit path, same as other short-lived agents.
