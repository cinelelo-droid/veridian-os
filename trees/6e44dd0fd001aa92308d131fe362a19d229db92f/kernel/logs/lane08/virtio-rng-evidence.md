# Lane-08 virtio-rng (round-5) — gate evidence

Device: QEMU `-device virtio-rng-pci,disable-legacy=on,iommu_platform=on`
(default /dev/urandom backend). Profile row `virtio-rng` in
tools/ci-boot-smoke.ps1 ($MarkerProfiles + $GateProfiles).

## Kernel bring-up chain (serial, virtio-rng.serial.log:162-172)

```
[RNG] device found bdf=0000:00:04.0 vendor=1af4 device=1044
[RNG] virtio-pci transport initialized
[RNG] broker MMIO grant issued base=0x8000004000 len=0x10000
[RNG] dma window hpa=0x4c71000 iova=0x70000000 len=0x1000
[RNG] virtio-rng negotiated features=0x300000000
[RNG] device status DRIVER_OK queues=1 size=8
[RNG] n=256 h=c767e8a6838a825e85ac2ac70c43b1b8d0cc7ff6fe96f1c13c3cf6b7da566481
[RNG] pool filled bytes=256
```

PCI probe (0x1044 modern id) -> ECAM command enable -> vendor-cap parse
-> broker manifest/provision/deliver_mmio over the register BAR -> VT-d
authorized domain 3 / attachment 3 for the rng BDF (blk owns 1, net 2)
-> PMM page mapped IOVA 0x7000_0000 -> reset/ACK/DRIVER -> VERSION_1 +
IOMMU_PLATFORM (0x3_0000_0000 — the entropy device defines no feature
bits) -> FEATURES_OK stuck -> single split requestq (size 8) -> one
device-writable descriptor -> bounded used-ring poll -> 256 real bytes
DMA'd -> constant-byte liveness pin passed -> kernel entropy pool fill.

## Ring-3 consumer surface: SYS_GET_RANDOM = 73

`rand` shell verb drains 32B via SYS_GET_RANDOM (abi twins:
kernel/src/syscall/abi.rs + shared/src/syscall_abi.rs, next free slot
after SYS_KLOG_READ=72). Same boot/session, three consecutive calls —
drain semantics proven live, each byte served exactly once:

```
rand: n=32 h=c767e8a6838a825e85ac2ac70c43b1b8d0cc7ff6fe96f1c13c3cf6b7da566481  <- pool bytes 0..31 (== boot head)
rand: n=32 h=d5572b199f1c8c2a4bdb881848e50888531619a5f4e96a1ce86901e3856f3310  <- pool bytes 32..63
rand: n=32 h=9e1fdf2257a48485482b758b8f05d1cb11e32db91004ce77b21062d5e33b4db5  <- pool bytes 64..95
```

## Absent-device SKIP (virtio-rng-absent.serial.log:157)

Same kernel image, QEMU without the rng device:

```
[RNG] virtio-rng device not present: SKIP
```

Boot continues unaffected; SYS_GET_RANDOM would return 0 (empty pool)
or a real refill through the retained queue when armed.

## Gate row status

`-Profile virtio-rng -NoLock`: markers **14/14 matched** (virtio-rng.gate.txt).
The ScriptedShell battery (79 shared steps + 2 `rand` extra steps) dies
at step 76/81 on a **pre-existing deterministic wall** unrelated to
lane-08: `CPTR_FRAME_UNTYPED` is a monotonic bump allocator — kill/reap
frees objects but never carved bytes (lane-09 audit,
commit 3fbff585c on an unmerged sibling branch). ~12 dyn-spawns drain
the 4 MiB pool; `run spawn_exit` at step 76 is spawn #13 and hits
`free=0`. The row is Advisory; the `rand` steps were proven by the
direct serial session above (same image, same recipe).

Two gate blockers WERE fixed in init/src/main.rs as part of this lane
(they gated every ScriptedShell row on this branch, not just ours):

1. `[spawn-srv] argv '...' N bytes` receipt restored — added by
   lane-03 938220119 but never merged onto this branch; battery step
   55 (`run hello foo bar` => `argv 'foo bar'`) could never match.
2. `[spawn-srv] spawned row N component via `run`` + the argv receipt
   now emit as ONE <=256B SYS_PRINT span (one SERIAL-mutex hold);
   three-separate-syscall emission let a racing child's
   `[hello] ... tid=` print bisect the line — observed: row digit ate
   into the child's tid, tag-strip "healed" 'spawned row 1' to
   'spawned row 61', step 73 burned the bound.

## Host coverage (r01a-host, 22 tests — all green)

virtio_rng.rs: id classification (0x1044/0x1005 accept, blk/net/foreign
reject), VERSION_1|IOMMU_PLATFORM-only negotiation + NotModern refusal,
4 KiB DMA-window layout + IOVA non-alias vs net, constant-byte liveness
pin (all-zero/stuck/real/empty), EntropyPool fill/read drain,
no-overwrite + refused accounting, refill-after-drain, wrap-around,
SYS_GET_RANDOM len clamp + flags discipline.
