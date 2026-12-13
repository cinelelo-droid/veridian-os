# Lane 2 wave48 prep — freeze index

Frozen 2026-12-13 on `orch47/lane2`. Design/analysis only: no
production code in the prep commits, nothing merged or pushed.
Persistence is planned, not implemented; no durability claim
exists until the two-boot proof (§8.7 of the assessment) runs.

## Documents

- [Wave47 freeze summary](2026-12-13-lane2-wave47-vfs-summary.md)
  (`74c47db1b`) — 9 serve-path test commits, vfs census
  1430 → 1439, full suite 1439/1439. Integrator flip: vfs
  1430 → 1439.
- [Persistent-storage assessment](2026-12-13-lane2-wave48-persistent-storage-assessment.md)
  — the single prep document, grown by section:
  - §§1–7 (`e83b088fd`) — what exists (D1 seed/flush core,
    read-only virtio-blk driver, deterministic image), the
    seam gap, options, smallest slice, risks, lane split.
  - §8 (`937015d38`) — Option B sector-RPC seam design:
    topology/caps (init slots 2104/2105, VFS locals 3/4,
    badge 1), RPC protocol, `SectorSink`, write-back order,
    failure/rollback, boot sequence, two-boot proof.
  - §9 (`1d69f3c03`) — D2 format sketch: shadow superblock,
    generation + CRC, copy-on-write regions, crash cases,
    D1 → D2 migration. Follow-on, not in the first slice.
  - §10 (`6cfb1426c`) — host fault-injection test plan:
    `FaultSink` harness, fail-Nth-write matrix, torn/dropped
    writes, poison, seed failures, D2 rows.
  - §11 (`b695a8e75`) — shell `write` verb × persistence:
    two durability points, stage table, error rendering,
    mock-mode honesty, test plan, implementation order.

## Architect decisions recorded (2026-12-13)

- **Option B** sector RPC (driver keeps DMA authority);
  D2 generation/checksum follows after the first slice.
- Atomicity: preflight + two-step honest rendering
  (`(file truncated)` qualifier) is the slice default;
  `ReplaceFile` atomic replace is post-slice, with D2.
- Poisoned sink: new `VfsError` persistence-down code
  accepted for slice implementation.
- Mock mode: volatile warning on first successful mock-mode
  write per boot is required; channel settled with Lane 1.
- **Empty write text = `Usage`, never truncate by
  accident** (§11.6); empty-file creation waits for a
  `touch`-shaped verb or `--` convention.

No prep decisions remain open. Implementation order is
§11.8 / §8.8; first step is the Lane 1 typed-error layer,
independently landable against the mock.

## Honest status

Wave47 lane work is host-TESTED (1439/1439 vfs-proto).
Wave48 prep is design evidence only: sector RPC, write
verb, D2, and the two-boot proof are unimplemented and
unobserved in a guest. Nothing in this lane is BOOTED.
