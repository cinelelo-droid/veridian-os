# lane-08 virtio-net MVP — gate evidence

Kernel-side virtio-net bring-up on a second PCI function, end-to-end through
the same machinery as the blk path: modern transport + broker grants + VT-d
authorized domain/context for the net BDF + PMM-backed DMA window.

## Gate run (virtio-net-mvp.serial.log / .gate.txt / .result.json)

    powershell -NoProfile -ExecutionPolicy Bypass -File tools\ci-boot-smoke.ps1
        -Profile virtio-net -NoLock -BuildTimeoutSec 900 -QemuTimeoutSec 300
        -LogDir target\ci-lane08-net3

Row `virtio-net` (advisory): KernelFeatures=virtio-net, -StorageD1 staging,
Smp=1, QEMU extras `-machine q35 -cpu max -device intel-iommu,dma-translation=on
-device virtio-blk-pci,...,iommu_platform=on -netdev user,id=n0 -device
virtio-net-pci,netdev=n0,disable-legacy=on,iommu_platform=on`.

Verdict: PASS, 15/15 ordered markers; build 14.8s + boot 4.1s.

Key serial lines (verbatim):

    [D1] blk device found bdf=0000:00:02.0 vendor=1af4 device=1042
    [PHASE4] virtio msix armed entry=0 vector=43 irq_token=11 table_bar=1
    [PHASE4] broker provisioned virtio-blk
    [NET] device found bdf=0000:00:03.0 vendor=1af4 device=1041
    [NET] virtio-pci transport initialized
    [NET] broker MMIO grant issued base=0x8000004000 len=0x10000
    [IOMMU] authorized guest-candidate domain id=2 root=0x4b2f000
    [IOMMU][VT-d] context programmed bdf=0000:00:03.0 did=2 slpt=0x4b2f000 ce@0x4b28180
    [NET] dma window hpa=0x4b30000 iova=0x60000000 len=0x4000
    [NET] virtio-net found mac=52:54:00:12:34:56
    [NET] device status DRIVER_OK queues=2 size=8
    [NET] link status=1
    [NET] rx buffers posted n=4
    [NET] tx ok used=2
    [NET] rx n=2 proto=0x0806 id=0 len=76 b0=0000
    [PHASE3] iommu self-test start            (post-attach, PASS)
    ...clean boot through to userland spawn...

- `tx ok used=2`: the ARP who-has-10.0.2.2 frame and the DHCP DISCOVER both
  completed through the VT-d translated window.
- `rx n=2 proto=0x0806`: SLIRP's ARP reply (ethertype 0x0806) + a second
  frame (DHCPOFFER) landed in posted buffers — rx proof via the same domain.
- blk/MSI-X/VT-d coexistence is in the same boot: blk at 00:02.0 keeps its
  domain 1 + MSI-X entry 0; net at 00:03.0 gets domain 2 — separate SLPTs,
  separate IOVA windows (0x4002_0000 vs 0x6000_0000).

## Absent-device SKIP run (virtio-net-mvp-skip.serial.log)

Same kernel/ESP, identical QEMU minus `-netdev/-device virtio-net-pci`:

    [NET] virtio-net device not present: SKIP     <- @4.8s
    [KERN] Interrupts enabled (STI)               <- clean boot continues
    [KERN] Found initramfs                        <- initramfs loads

QEMU's implicit default NIC (e1000e) does not classify — fail-closed SKIP.

## Latency fix landed in this commit

First green run had the rx marker at @262s of a 300s budget. Root cause was
NOT delivery latency: SLIRP answers inside ~1s, but the poll only exited when
all RX_POSTED=4 buffers completed — and only 2-3 replies ever come. Now the
poll breaks on the first completion after a 2M-iter drain window (plus an
immediate post-tx re-kick and a 200k-iter re-kick cadence, since QEMU flushes
queued rx packets on queue notify and each doorbell write is a TCG vmexit
that schedules the iothread). Result: marker @4.1s, gate 19s total.

## Host tests

    cd <neutral> && RUST_MIN_STACK=16777216 cargo test
        --manifest-path kernel/tests/r01a-host/Cargo.toml

r01a-host suite: 1935 passed / 0 failed / 19 ignored (+19 doctests).
Net coverage: 6 tests inside virtio::net + 16 in virtio_net::tests —
device-id classification, MAC|STATUS|VERSION_1|IOMMU_PLATFORM-only mask
(offload bits refused), 16 KiB window layout vs queue_gate extents,
ARP/DHCP wire bytes, rx parser bounds.

## Honest limitations

- Polling completions only: no MSI-X vector is programmed for net queues
  (queue_msix_vector = 0xFFFF); blk's MSI-X machinery is not yet reused for
  net. rx/tx proofs are used-ring polls.
- No handoff-table registration: the device never enters VIRTIO_DEVICES;
  no syscall/ring-3 consumer can reach it (dma_map_and_record needs a
  handoff handle — deferred to a future net-driver milestone).
- No offload bits negotiated (CSUM/TSO/GSO/MRG_RXBUF/CTRL_VQ/MQ all
  refused); fixed 12-byte VERSION_1 virtio-net header; single-descriptor
  tx chains; 4 posted 2 KiB rx buffers.
- Two fixed tx probes (ARP + DHCP DISCOVER) — no retry, no socket API.
- Row marked Advisory=1 pending consecutive greens (same discipline as
  storage-d2/d3 promos).
