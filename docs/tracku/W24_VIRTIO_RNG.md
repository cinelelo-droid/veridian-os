# w24-virtio-rng -- the guest's first byte-exact-verified virtio_rng entropy read, first on the shipped cmdline since w19

Successor of `w19-rng-bind`, `w22-virtio-console`, and
`w23-tcp-handshake`, dispatched on `feat/w24-virtio-rng` off
`wave1/integration` (tip `fe2072df6`). The virtio-rng PCI leg has
existed in the model since w13, and w19 proved the bind+read path
under its own gate -- but w20-shell-interact dropped `rngprobe`
from the guest cmdline, so every tip boot since shows only the
kernel-side hwrng pool fills (`w13 rng head=` chains) with zero
guest-visible byte evidence: on the shipped userspace as it has
run since w20's drop, no data path through the rng function had
been proven, and no read had been verified byte-exact. This lane
closes that: the guest reads real entropy bytes end-to-end on
the current cmdline, verified byte-exact for the first time.

## The path

`rngprobe` re-armed at the cmdline tail (after `reboot=t`; the
merge-22 audit pin's forbidden `nohz=off rngprobe` adjacency stays
absent). The booted initramfs -- the runtime-built
`target/linux-guest/initramfs.cpio` of the tools/linux-guest
Buildroot recipe (`post-build.sh` stages `/usr/bin/rng-probe`;
the committed `kernel/payloads/linux/` pair is unmodified) --
carries the w19 probe binary as-is, zero userspace bytes
authored. `/init` runs the probe FIRST,
ahead of pf-probe and con-probe:

1. The guest binds `virtio_rng` on pci `00:04.0` (`vendor=0x1af4
   device=0x1044`, `driver=virtio-pci`; virtio bus `id=0x0004`,
   `status=0x0000000f` = ACK|DRIVER|FEATURES_OK|DRIVER_OK).
2. The kernel driver registers `/dev/hwrng` (`avail=virtio_rng.0`,
   `cur=virtio_rng.0`).
3. `dd if=/dev/hwrng bs=64 count=1` -- a real userspace read: the
   hwrng core returns bytes from a requestq chain the model
   already completed (pool buffers are filled at bind; the read
   consumes one and reposts it, which is itself another served
   chain).
4. The probe prints the 64 bytes verbatim:
   `[rngprobe] dd rc=64 bytes=64 hex=<128 hex chars>`.

Negotiation stages verbatim on the host side: `w17 rng io wr
off=20` traces reset `0x0` -> ACK `0x1` -> DRIVER `0x3` ->
FEATURES_OK `0xb`; the `w17 rng done:` census latches DRIVER_OK
(`dok=1`), the queue program (`qpgm`/`qen`), the MSI-X vector
writes (`vecw`), and the doorbell (`bell`).

## Mechanism

Wire side (test-domain, `vmm_smoke` -- zero kernel/src bytes):

- `W13Entropy` (the seeded xorshift64* backend, seed
  `W13_RNG_SEED = 0x5713_5EED_D11C_E47E`) gains a 16-deep ring
  `fp[16]`: every `fill()` records its first <=8 emitted bytes
  under slot `fills & 15` before bumping `fills`.
- `w13_service` snapshots `f0 = entropy.fills` before each service
  step; when a chain completes it prints
  `w13 rng head= descs= bytes= fp=<16 hex>` -- the fingerprint is
  the head bytes of the chain's first fill, i.e. the first bytes
  the model copied into the guest's descriptor.
- The model is UNCHANGED: `vmm_smoke/src/virtio/rng.rs` untouched;
  each posted span is filled per-descriptor in `CHUNK=512` slices
  via `backend.fill`, the chain lands on the used ring, and the
  completion interrupt decision follows the guest's MSI-X table
  programming (`w14 rng done: ... en=1 vec=0x0,0x1,0xffff`,
  `w14 irq inject addr=0xfee00000 data=0x24` x4 -- the rng
  requestq's delivered data word, each inject one line before
  its `w13 rng head=` chain print and rng's `msi=4` census
  accounting for exactly those; `vec=` prints the MSI-X
  TABLE-ENTRY indices, not data words, and in this run's
  allocation the console rx/tx queues own `0x21`/`0x22` and blk
  `0x25`).

## Byte-exactness

The stream is fully re-derivable: fill #k emits the next
`ceil(len_k/8)` xorshift64* states little-endian. Every logged
rng chain this run is a single 8-aligned fill of 64 bytes, so the
stream position of chain i equals the cumulative byte count of
chains 0..i. The host pin re-derives the stream from the seed and
asserts:

- every printed `fp` equals `stream[pos..pos+8]` for that chain's
  cumulative `pos` -- the fingerprint is honest;
- all printed fps are pairwise distinct (multi-read-distinct --
  the stream advances every fill, made observable not assumed);
- the `dd` hex block equals `stream[pos_j..pos_j+64]` for some
  64-byte chain j whose print precedes the dd line -- the guest's
  bytes are exactly the bytes the model wrote through the
  descriptor chain, used ring, and interrupt path;
- the dd block is nonzero.

The entropy is **deterministic and NON-CRYPTOGRAPHIC** -- a
seeded xorshift64* in the test domain, named here verbatim as the
lane spec requires ("deterministic seed is fine and honest; name
it"). It is not a TRNG and would not be presented as one; what is
proven is the full virtqueue datapath carrying real bytes into
the guest.

## Regression legs (same boot)

`VMM_SMOKE_FEATURES=w22-virtio-console` presents the console fn
as on prior runs: pci `00:05.0` `id 0x1043`, negotiated
`dok=1`, `w22con done:` carrying tx/rx bytes. virtio-blk on
`00:02.0` negotiates `dok=1` and moves sectors through its queue.
Neither regressed.

## Evidence

`kernel/logs/w24-virtio-rng/carrier-release.host-smp1-m768.log`
(sha256 4111b10c07f86f8b01b3e6fdcd38032c9f0925f353ba7b231da6c5eee86c84c1,
332,494 lines) -- leg-side verbatim needles `w13 rng head=0
descs=1 bytes=64 fp=cf2e19c3d0f8df08` (+3 more fp=), `w17 rng io
wr off=20 n=1 v=0x{0,1,3,b}`, `w14 irq inject
addr=0xfee00000 data=0x24` x4 (each immediately preceding its
`w13 rng head=` print), closing censuses `w13 done:
rng_present=1 rng_fills=4 rng_bytes=256 rng_needs_reset=0
rng_notify=1 req=4`, `w14 rng done: ... en=1 ... msi=4`, `w17
rng done: ... dok=1`, and the `[vmm_smoke] exiting; teardown via
SYS_PROCESS_EXIT` terminal marker; guest-side COM1 subsequence
needles (the shared UART interleaves the probe's ioperm bytes
with the init `veridian-ldd guest:` banner mid-line, so these are
pinned as ordered subsequences of the `[guest] ` relay stream,
every byte present in order) `veridian-ldd guest: w19 rngprobe
begin`/`end`, `[rngprobe] pci 00:04.0 vendor=0x1af4
device=0x1044 driver=virtio-pci`, `[rngprobe] virtio virtio2
id=0x0004 status=0x0000000f driver=virtio_rng`, `[rngprobe]
hwrng avail=virtio_rng.0 none cur=virtio_rng.0`, and `dd rc=64
bytes=64 hex=c78ba3cd9abd352b...` -- the read's hex block
byte-exact = chain 1's fill, an earlier-completed pool buffer.
Sidecar:
`kernel/logs/solo-integration/w24-virtio-rng.cmd.txt`. Host pins:
`kernel/tests/r01a-host/src/r_w24_virtio_rng.rs` (11 tests).

## Bound (named, honest)

- The entropy source is seeded xorshift64* -- deterministic and
  NON-CRYPTOGRAPHIC; the lane proves the datapath, not entropy
  quality.
- The hwrng core may serve the read from ANY earlier-completed
  pool buffer, not a chain the read itself posted -- the pin
  matches the dd block by content against earlier-completed
  chains rather than assuming an index.
- The `fp=` print covers at most the first 16 chain prints (the
  `w13 rng` print bound); censuses count every served chain
  regardless.
- Guest serial text interleaves mid-line on the shared COM1
  UART this run (the probe's byte-wise ioperm writes race the
  init `veridian-ldd guest:` banner writer): the `[rngprobe]`
  lines are present as ordered subsequences of the `[guest] `
  relay stream -- every expected byte in order, foreign bytes
  skipped -- never as verbatim log lines. The pin asserts the
  subsequence form and names it here; leg-side `[vmm_smoke]`
  lines remain atomic and are pinned verbatim.
