# Lane-08: virtio-blk queue-lifecycle churn (unmount/remount soak)

Task: N repeated unmount→remount→read/write cycles through the D3 wire
ops only (storage-d2 proved the single round-trip; this adds the LOOP),
watching for descriptor drift, lost completions, and provider/endpoint
exhaustion.

## What was added

### Guest side — `crates/virtio-blk-driver/src/main.rs`

`d3b::mount_churn(vfs_ep)`: `CHURN_CYCLES = 12` rounds, each round:

1. `OPEN scratch.bin (WRITE)` → `WCHUNK` stream (48-byte per-cycle
   pattern) → `WRITE` commit → `CLOSE`
2. `SYNC` → `UNMOUNT` → `REMOUNT` (the remount re-probes the superblock
   THROUGH the `blk` provider — a real `LOAD_RANGE` device round-trip)
3. `OPEN scratch.bin (READ)` → `READ` 48 bytes → `CLOSE`, byte-compare
   against this cycle's pattern

Per-cycle pattern: `"VERIDIAN-D3-CHURN cNN "` + fill byte `'A'+N-1`
(cycles stamp A..L), so a stale-content readback across a mount
boundary fails the byte check instead of passing on the previous
cycle's bytes.

Per-cycle serial marker: `[D3] churn cycle NN/12 ok`; final
`[D3] churn complete: PASS cycles=12`. Any failure prints
`[D3] FAIL reason=churn-*` and parks — the ordered marker chain in
`tools/ci-boot-smoke.ps1` (`storage-d3` profile) stalls at the last
completed marker, which bounds WHERE the stall landed.

### Device surface exercised per round

- write commit → `STORE_RANGE` → `VirtioBlkDriver::write_sectors` on
  queue 0
- remount probe → `LOAD_RANGE` → `read_sectors` on queue 0
- readback → `LOAD_RANGE` → `read_sectors` on queue 0

12 rounds ≈ 36+ device requests over the shared 3-descriptor chain;
queue size is 8, so the avail/used cursors wrap the ring ~5 times —
the descriptor-drift / lost-completion / suppressed-notify hazard
class the one-shot D2 paths never reach.

### Host pins — `kernel/tests/r01a-host/src/d3_mount_chain.rs`

Three tests pinning the wire-level invariants the loop relies on:

- `mount_gate_cycles_cleanly_across_churn_rounds`: the MountGate
  accepts sync→unmount→remount identically for 12 rounds and fails
  closed while unmounted (no mount-flag/staged-coverage state leak).
- `provider_requester_endpoint_survives_every_remount_probe`: ONE
  HELLO deposits the requester endpoint; 12 subsequent `LOAD_RANGE`
  probes all still get served (the provider-endpoint-exhaustion
  hazard's host-visible shape).
- `churn_write_stream_coverage_never_crosses_a_cycle`: an unmount
  drains `staged`; a stream interrupted by teardown can never supply
  coverage to the next round's commit (splice restart at byte_off==0).

### Cross-suite flake fix — `kernel/tests/r01a-host/src/`

`sec13_virtio_owner.rs` moved from a file-local `TEST_LOCK` to the
suite-wide `crate::test_sync::SHARED_STATE`, and every `virtio_*`
test that reaches `virtio::handoff` shared statics (`VIRTIO_DEVICES`,
`reset_devices`, window/arm records) now holds `test_sync::lock()`.
A file-local mutex cannot exclude sibling virtio suites mutating the
same device table — the cross-module fixture-reset flake class.

### Merge-artifact fix — `kernel/tests/r01a-host/src/lib.rs`

Merge `57ede5c` double-applied the `iommu` facade's
`unmap_domain_iova`/`flush_domain_iotlb` block (E0428 under
`--features iommu-program` — the lane's two gated `device_reset_*`
pins could not compile). Removed the second copy; the feature build
is green again.

## Results

- Host tests (neutral dir, `RUST_MIN_STACK=16777216`,
  `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml
  --no-fail-fast`):
  - default features: **1772 passed / 0 failed** (19 ignored)
  - `--features iommu-program`: **1780 passed / 0 failed** (the two
    feature-gated `device_reset_*` pins compile again after the lib.rs
    merge-artifact fix)
- QEMU storage-d3 profile (`ci-boot-smoke.ps1 -Profile storage-d3`,
  TCG host, SMP=1, virtio-blk + intel-iommu):
  - **PROFILE storage-d3 PASS markers=33/33 advisory=1**,
    `worst row exit: 0`
  - Serial: `kernel/logs/lane08/storage-d3-churn.serial.log` —
    `[D3] churn cycle 01/12 ok` .. `[D3] churn cycle 12/12 ok`
    interleaved with `vfs server: unmount ok`/`remount ok` per round,
    closing `[D3] churn complete: PASS cycles=12`.
  - Gate output: `kernel/logs/lane08/storage-d3-churn.gate.txt`
  - Timing: boot 30.1s for the full 33-marker chain — no stall, no
    retry, no drift across 12 mount cycles (≈36 device requests, ~5
    avail/used ring wraps on the 8-deep shared chain).

## Bugs found

1. **E0428 merge artifact (pre-existing on branch, fixed here):**
   `kernel/tests/r01a-host/src/lib.rs` carried two identical
   `unmap_domain_iova`/`flush_domain_iotlb` facade blocks after merge
   `57ede5c`; `--features iommu-program` could not compile. Deduped.
2. **No churn defect:** the 12-round soak produced zero hangs, zero
   lost completions, zero endpoint exhaustion — the queue-lifecycle
   under unmount/remount churn is clean at this rev.

## Blockers / notes for integration

- `tools/create-disk.ps1` has a benign committed merge-dup
  (`$initramfsEntries += virtio_blk_driver/vfs_server` appears twice —
  tar tolerates duplicate entries; run was green). Left as-is, not
  lane-08 scope.
- `evidence/run-storage-d1.ps1`: lane helper script (SkipBuild run of
  the storage profile); committed as lane tooling.
