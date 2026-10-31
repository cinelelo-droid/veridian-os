# W20 -- net-traffic: the first real virtio_net packet, Tx and Rx

Lane `w20-net-traffic`. Base `origin/wave1/integration`
(w19-probe-wedge merged @4a02bf576). Carrier recipe
`tools/run-w3-linux-guest-r2.sh --linux-guest-carrier --cpu host
--smp 1 --memory 768 --release`; canonical log
`kernel/logs/w20-net-traffic/carrier-release.host-smp1-m768.log`;
sidecar `kernel/logs/solo-integration/w20-net-traffic.cmd.txt`;
guest payload = Buildroot 7.1.13 bzImage (`tools/linux-guest`
recipe, VIRTIO_NET=y built-in) + the net-init initramfs
(`pack-net-initramfs.sh`, `src/net-init.c` -- the w19 persona,
hardened under its pinned needles, see below).

## The brief, verbatim

Push the first real frame through the virtio_net model e2e. Bring
the interface up guest-side (the w19 net-init ioctl path -- minimal
path sanctioned; udhcpc/dhcp not needed for the bound). Serve TX:
guest TX descriptors drained, census `txk>=1` with frame bytes
traceable. Serve RX: a frame injected via the model's own RX path
(named honestly -- SYNTHETIC, not loopback) and the guest consuming
it (`rxk>=1`). IRQ: virtio_net MSI delivery (addr=0xfee00000 latch)
observed for net vectors. Evidence: committed carrier log with
`txk>=1` AND `rxk>=1` (or an honest named bound with the blocker
discriminated).

## Root cause, named: the wedge's surviving half

The w19-probe-wedge fix (the `_CRS` window floor) restored BAR
assignment and the full negotiation transcript -- and revealed a
second, smaller defect underneath it. The committed w19 tip census
line: `io=57,113 dfeat=12 acc=4 st=13 dok=0 fok=2 qpgm=48 qen=0
vecw=30` -- the guest ran the whole vq-setup loop THREE times
(two passes under the per-vq vector policy, then one under the
shared-vector fallback), each pass programming both queues
completely (queue_size, desc/avail/used GPAs, msix_vector
write+verify, queue_notify_off read) and writing one queue's
vector back to NONE, before the driver gave up with status
`0x8b` (FAILED) after the third pass. `queue_enable` was never
written.

Decoding against upstream linux (`drivers/virtio/
virtio_pci_modern{,_dev}.c`): `vp_find_vqs` never reaches its
`vp_modern_set_queue_enable` loop unless every `setup_vq`
succeeds. The single-queue teardown names the failing call --
`setup_vq`'s LAST step:

```c
vq->priv = (void __force *)vp_modern_map_vq_notify(mdev, index, NULL);
if (!vq->priv) { err = -ENOMEM; goto err; }
```

and inside `vp_modern_map_vq_notify` the guest's `notify_base` is
always non-NULL here (our notify cap's `cap.length` was 4 -- under
PAGE_SIZE, so `vp_modern_probe` whole-maps it), leaving exactly one
possible NULL:

```c
if ((u64)off * mdev->notify_offset_multiplier + 2
    > mdev->notify_len) { ...; return NULL; }
```

`notify_len` is the cap's `length` field -- which the model
emitted as `NOTIFY_ELEM_BYTES` (4). Queue 0 passes (`0*0x1000+2 <=
4`); queue 1 fails (`1*0x1000+2 > 4`). Single-queue devices
(virtio-blk, virtio-rng) can never hit the bound -- which is why
blk bound `dok=1` on the same tip while net could not.

**Fix (vmm_smoke/virtio/pci.rs):** the notify cap's `length` is
now `notify_len` -- `NQ * NOTIFY_MULTIPLIER`, next_power_of_two --
i.e. the whole doorbell region the BAR itself advertises (the
same value QEMU publishes: `cap.length` = the notifier BAR size).
For NQ=2 that is 0x2000 > PAGE_SIZE, so the guest switches to the
per-VQ `pci_iomap_range` path and both queues map cleanly.

ZERO kernel/src bytes; one field in test-domain config bytes, same
class as the w19 wedge fix.

## Root cause, named: the dead TX path (F-W20NT-2)

With the probe wedge dead the census went green end to end
(`dok=1 qen=2 st=15`) -- and TX still never fired on the
intermediate (post-notify-fix, pre-LINK_UP) probe run: `npf=1`
(only the RX notify page ever faulted), `txk=0 txc=0 txb=0`,
while the RX doorbell and its 42-byte fill worked and blk's
queue drained through the same engine. That intermediate state
is uncommitted probe evidence -- no committed artifact carries
a `dok=1` census with `txk=0`; the only committed `dok=1`
census is the final `npf=2 txk=1 rxk=1` line below. The guest
was emitting NOTHING at L2 or L3 -- UDP sends, ARP who-has,
even a raw AF_PACKET frame all returned success to userspace
and produced zero descriptors.

The mechanism: the leg's W12 cfg image published `status = 0`
(LINK_DOWN -- "the honest register state for a null wire" at
w12/w19 time). With carrier off, linux's linkwatch runs
`dev_deactivate` -- the root qdisc swaps to `noop_qdisc` and
every egress is dropped below `ndo_start_xmit`. The avail ring
never advances, the TX doorbell page is never written, and
`txk` can never fire. Confirmed discriminator-side: after the
flip the guest's own `carrier` file reads `1`, `operstate`
reads `up`, and `/proc/net/dev` shows real TX counts.

**Fix (vmm_smoke/linux_leg.rs):** the wire is NOT null -- the
w19 scripted wire serves RX replies and drains TX chains, so the
link is live by construction. `W12_CFG` now advertises
`STATUS_LINK_UP`. One const in the test-domain cfg image.

## net-init hardening (evidence integrity, pinned needles kept)

Three evidence-path fixes, all inside the w19 persona's pinned
needle set:

- `mark()` wrote `/dev/console` (blocking) BEFORE the com1
  outb path; a jammed console starved every marker after the
  PCI:CLS probe line. Now `com1_raw` first + the console open
  carries `O_NONBLOCK`.
- The klog dump's `strstr(p, needle)` scanned to end-of-ring,
  so a kernel that actually probed virtio printed ~the whole
  ring (hours of serial churn). Now a bounded 160-byte line
  copy is matched instead (`strstr(tmp, ...)`).
- New discriminating emits: an AF_PACKET raw frame after ifup
  (`w19 netinit rawtx rc=`, needs no ARP resolution), plus
  `/sys/class/net/eth0/{carrier,operstate}` and `/proc/net/dev`
  dumps (`w19 netinit carrier=/oper=/netdev`) -- the guest's
  own counters as RX/TX corroboration.

## What runs

net-init (the w19 persona + the hardening above): mounts the
kernel filesystems, polls `SIOCGIFINDEX` for eth0, assigns
`10.0.2.15/24` via ioctl, sets `IFF_UP|IFF_RUNNING`, emits a
raw AF_PACKET frame (`52:55:0a:00:02:02` <- `02:76:65:72:69:64`,
etype 0x88b5, payload `veridian w20 raw`), fires three
`sendto()` datagrams at `10.0.2.2:9`, dumps carrier/operstate/
`/proc/net/dev`, dumps `/proc/net/arp`, parks. Unresolved sends
emit real ARP who-has frames on the TX queue. No udhcpc -- the
static address is the minimal path, per the brief.

The model side is w19's instrumentation verbatim:
`w12_service`/`w12_service_rx` drain chains on the per-queue
doorbell pages (BAR1+q*0x1000 NPFs -> `w19 bell q=N` -> service);
TX post-header bytes go to the wire and print `w19 tx frame=`;
RX serves `W15_RX_FRAME` -- a SYNTHETIC authored ARP reply
(dst the LEG_MAC, src 52:55:0a:00:02:02, who-has 10.0.2.15
answered by 10.0.2.2) -- into the guest-posted RX buffers and
prints `w19 rx frame=`. Completions raise the queue's MSI-X entry
via `w14_deliver` -> `lapic.msi_write(addr=0xfee00000)`.

## Evidence

`kernel/logs/w20-net-traffic/carrier-release.host-smp1-m768.log`
(sha256 `289dfdd63bdab0f7...`, 259,454 lines), run 2026-10-03:

- Probe: all three virtio fns bound (`status=0x0000000f`),
  `pci3 driver=virtio-pci`, `virtio-pci-modern` claimed BAR1,
  `if=eth0 idx=2 mac=02:76:65:72:69:64`, `net=eth0`.
- RX path: `w19 bell q=0 gpa=0x10000000` (first write to the
  rx doorbell page NPFs and arms RX), `w19 rx frame=` 42 bytes,
  `w12 rx head=0 bytes=42`.
- TX path: `w19 bell q=1 gpa=0x10001000`, `w19 tx frame=` bytes
  printed twice in-window -- an IPv6-multicast autoconf emit
  (dst `33:33:00:00:00:16`, etype `0x86dd`) and the raw
  AF_PACKET frame (dst `52:55:0a:00:02:02`, etype `0x88b5` --
  `w19 netinit rawtx rc=30 errno=0`).
- Guest corroboration: `w19 netinit carrier=1`,
  `w19 netinit oper=up`, and the `/proc/net/dev` line
  `eth0: rx=42B/1pkt tx=248B/4pkts` mid-run.
- Final census: `dok=1 qen=2 st=15 npf=2 atx=43159 arx=2 dsc=12
  etx=0 erx=0 txk=1 rxk=1 rxp=0 txc=11 txb=742 arm=1 rxf=1
  rxb=42 used=12 irq=11 held=0 msd=11`.
- IRQ: `w14 net done: ... dec=11,0,0,0 msi=11,0,0,0,0,0`,
  `w14 irq inject addr=0xfee00000` latch lines,
  `w14 done: msi_delivered=15 latched=15`.
- Run closes through `w19 netinit park` + teardown via
  `SYS_PROCESS_EXIT`.

`txk=1` AND `rxk=1` -- the lane's goal is met for both
directions. `txk`/`rxk` count doorbell-page NPFs (each page
gmem-maps on its first write), so 1 each is the maximum the
census can ever report; the real flow volume is `txc=11`
descriptor chunks / `txb=742` bytes drained.

## Bound

RX is SYNTHETIC by construction -- `W15_RX_FRAME` is an
authored ARP reply the model pushes into guest-posted buffers;
it is not a looped-back copy of anything the guest sent.
Guest-side consumption is proven (rx_bytes=42 in `/proc/net/dev`
== the served frame exactly) -- but the guest's ARP entry for
`10.0.2.2` stays `INCOMPLETE` (flags `0x0`) through the park,
and the cause is ordering, not fields. The reply's fields
already satisfy the solicitation exactly: its sender
(`52:55:0a:00:02:02`/`10.0.2.2`) is the who-has target and its
target is the solicitor (`LEG_MAC`/`10.0.2.15`). What fails is
timing: the one-shot reply is delivered at device-open on the
first RX doorbell-page fault (line 187926), ~3,479 lines before
the first UDP send that would create the solicitation (191405).
Linux creates no neighbour entry from an unsolicited ARP reply
(`arp_process` looks the sender up with `__neigh_lookup(...,
creat=0)`), so the reply is dropped; and `W12Wire` serves
`W15_RX_FRAME` exactly once (`rx_len` returns the frame only
while `rx_armed`, consumed on the first fill), so the who-hases
that finally go out find the wire already drained and the entry
sits INCOMPLETE forever. The lane's bound is named that way:
RX consumption yes, ARP resolution of the probe target no --
answer-on-demand injection (a reply the wire serves in
response to the solicitation itself, e.g. triggered by a
second solicitation) is successor-lane work, not a datapath
defect.

`txk=1`/`rxk=1` are page-fault counts (one map per page);
later doorbell writes do not NPF. `atx=43159` counts per-exit
polls, not TX frames -- flow is `txc`/`txb`/`dsc`. The
`w19 tx frame=` print covers heads it can render; the census
is the authoritative count.

## Verification

- `cargo check -p vmm_smoke --target x86_64-unknown-none` -- PASS
- `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml
  --lib` -- (suite diff vs base in the sidecar's EXPECTED-RED
  classes)
- `bash tools/check-abi-freeze.sh` -- PASS
- `rustfmt +nightly-2026-09-02 --edition 2021` on authored files
- US-ASCII on authored lines
