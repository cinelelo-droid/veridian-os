# Lane 08 — VT-d DMA translation live for virtio-blk (PHASE3 self-test executed)

Status: QEMU storage-d3, kernel build `storage-d1` (= pci-program ->
iommu-program). `[PHASE3] iommu roundtrip PASS` and
`[PHASE3] iommu fault-path PASS` (method=unit-level) now print on the
live run — previously both lines SKIPped with
`reason=translation-not-enabled`.

## What was actually missing

The VT-d backend was already complete end to end on the merged tree —
DMAR discovery, root/context table alloc + programming, second-level
page-table walks, IOTLB/context invalidations, the authority-gated
`map_iova`/`unmap_iova`, and the PHASE3 self-test itself. The serial
even showed `context programmed bdf=0000:00:03.0 did=1` and non-identity
leaf PTEs (`iova=0x40020000 -> hpa=0x87cc000`). Two wiring gaps kept the
evidence invisible:

1. `intel_vtd::program_device_context` enabled translation in hardware
   (GCMD SRTP|TE write + GSTS.TES poll) but never set
   `IommuUnit.translation_enabled`. Every flag consumer — the self-test
   gate, `deprogram_device_context`'s flush scope, `flush_domain_id`'s
   unit filter, `drain_device_fault_events` — read the stale `false`.
2. `selftest::run_selftest` ran inside `iommu::program()` — before
   `virtio::boot_selftest::run_boot_test` attaches the device. Under the
   default dry-run blocked-domain policy the attach is the only TE-enable
   site, so the gate could never observe TE at that point.

## Change

- `kernel/src/iommu/intel_vtd.rs`: after the TE poll succeeds (or TES was
  already set), `program_device_context` now records
  `unit.translation_enabled = true` once and logs
  `[IOMMU][VT-d] translation enabled unit=<n> (device attach)`. Also
  fixes the latent detach/flush-scope bugs above — a TE-live unit no
  longer masquerades as unarmed.
- `kernel/src/iommu/mod.rs`: `program()` no longer invokes the self-test;
  new `iommu::run_selftest()` wrapper locks the manager and runs it.
- `kernel/src/main.rs`: the boot hook calls `iommu::run_selftest()` after
  `virtio::boot_selftest::run_boot_test` (and after `iommu::program` on
  non-pci-program builds — same effective site as before there).
- Fail-closed preserved: DMAR absent / program failure / attach failure
  still leaves every unit flagged false -> the SKIP pair prints (now
  unconditionally, even on the unsupported path where nothing used to
  print at all).
- `kernel/tests/r01a-host/src/phase3_tests/selftest.rs`: two source pins —
  TE poll precedes the flag write in `program_device_context`; the boot
  hook orders `iommu::run_selftest()` after the virtio attach arm.
- `tools/ci-boot-smoke.ps1`: merge-resolved a duplicate `storage-d3`
  marker block (both parents added it at different anchors; parser
  rejected the duplicate hashtable key).

## Evidence (target/ci/profile-storage-d3/boot-smoke.serial.log)

    [IOMMU][VT-d] context programmed bdf=0000:00:03.0 did=1 slpt=0xa091000 ce@0xa08b180
    [IOMMU][VT-d] translation enabled unit=0 (device attach)
    [PHASE3] iommu self-test start
    [PHASE3] iommu roundtrip window iova=0xf000000000 len=0x4000 pages=4 hpa=0xa092000
    [PHASE3] iommu roundtrip map ok domain=2
    [PHASE3] iommu roundtrip readback ok
    [IOMMU] flush_iotlb: issuing hardware invalidation
    [PHASE3] iommu roundtrip unmap+flush ok
    [PHASE3] iommu roundtrip post-unmap fail-closed ok
    [PHASE3] iommu roundtrip PASS
    [IOMMU][VT-d] unit=0 fault status clear
    [PHASE3] iommu fault-path method=unit-level
    [PHASE3] iommu fault-path PASS
    [PHASE3] iommu self-test complete
    ...
    [PHASE4] virtio msix armed entry=0 vector=43 irq_token=11 table_bar=1
    [BLK] irq wake path live
    [D1] VT-d leaf iova=0x40020000 hpa=0x87cc000 pte=0x87cc003
    [PHASE4] dma translation verified (IOVA != HPA)

Gate: `tools/ci-boot-smoke.ps1 -Profile storage-d3` — PASS, 33/33 ordered
markers, exit 0 (full locked build + QEMU run, no -NoLock/-SkipBuild).
Serial + gate tail: kernel/logs/lane08/iommu-translation-d3.{serial.log,gate.txt}.

## Honest limitations

- Fault-path is `method=unit-level` (FSTS/FRCD read + the post-unmap
  fail-closed leaf check): no device is attached to the self-test domain,
  so no hardware fault is *injected*. A deterministic device-DMA fault
  (bad-GPA queue -> FRCD record -> drain/recover) remains the G2 QEMU
  follow-up the method marker already names.
- The virtio-blk device itself is the only attached device; all other
  PCI devices stay in the blocked domain (default-deny preserved).
- AMD-Vi attach path is still a documented stub (QEMU profile exposes
  Intel VT-d only).
