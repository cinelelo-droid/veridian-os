# Lane-08: VirtIO device-lifecycle reset + notification-suppression coverage

Host-test additions in `kernel/tests/r01a-host/src/virtio_lifecycle.rs`
(registered in `lib.rs` next to `virtio_queue_dma_edge`). 18 tests on the
default feature set, 20 under `--features iommu-program` (two pins for the
fail-closed backend-unmap ordering are feature-gated).

## Coverage map

- (a) Device reset / deactivation while configured state is live:
  - `device_reset_retires_window_and_queue_arms`: a registered device with
    a recorded DMA window and armed queue records resets clean — window
    slot freed, all `MAX_TRACKED_QUEUES` arms cleared — so a subsequent
    `record_window` succeeds instead of wedging on `OrderingViolation`.
  - `device_reset_notify_no_longer_targets_stale_doorbell`: after reset
    the notify path no longer resolves the old doorbell offset (the arm
    record is gone), and a fresh queue setup can re-arm the slot.
  - `device_reset_on_unconfigured_entry_is_clean`,
    `device_reset_idempotent_and_keeps_handoff_latch`: reset of a
    never-configured entry is a no-op; a second reset keeps working and
    the mint-once `handed_off` latch is preserved (reset ≠ revocation —
    the outstanding capability is still the same registration).
  - `device_reset_rejects_inactive_and_unknown`: `DeviceInactive` for a
    revoked slot, `DeviceNotFound` for an empty/out-of-range handle.
  - `reset_then_revoke_leaves_clean_tombstone`: reset followed by
    `revoke_device` leaves a fully clean tombstone (no window, no arms,
    inactive).
  - `revoke_retires_window_and_queue_arms`: revocation now also clears
    the armed-queue records — previously the tombstone kept claiming
    configured queues the device no longer had.
  - `iommu-program` arm ordering (feature-gated):
    `device_reset_failed_backend_unmap_keeps_record` pins that a failed
    backend unmap keeps the window record (only evidence of a
    still-live translation) and reports `OrderingViolation`, while the
    armed-queue records are still cleared — they describe hardware state
    the reset already erased, independent of the unmap outcome.
    `device_reset_window_without_domain_clears` pins the no-domain arm.
- (b) Split-ring notification suppression semantics:
  - `flags_suppression_still_commits_accounting`: `avail.flags` with
    `VIRTQ_AVAIL_F_NO_INTERRUPT` suppresses the intent while the used
    element (id/len), `used.idx`, and both cursors still commit.
  - `avail_notification_policy_writes_and_gates`: device→driver side —
    `used.flags` `NO_NOTIFY` written by the driver gates the kick path.
  - `deferred_used_event_never_loses_completions`: EVENT_IDX arm — a
    `used_event` threshold of 3 suppresses commits 0..2, fires exactly on
    the crossing commit, and every suppressed commit still lands its
    used element + cursors (no lost accounting).
  - `used_event_threshold_semantics` / `need_event_boundary_table`:
    explicit expected-value tables pinning `need_event` wrap-aware
    boundary semantics (incl. u16 wrap) rather than recomputing through
    the function under test.
  - `event_idx_ignores_avail_flags`: with EVENT_IDX negotiated, stale
    `avail.flags` bits are ignored — only `used_event` governs.
  - `reserved_avail_flags_fail_open` / `suppression_read_faults_fail_open`:
    unknown flag bits and unreadable suppression state never suppress —
    both fail open to `Required`.
- (c) Deactivate → activate / handle-reuse hygiene:
  - `reset_cycle_allows_full_reinit`: reset → re-init on the same handle
    starts from a clean configured-state slate (free window slot, no
    armed queues, setup gate accepts a fresh ring) while registration
    state survives (still active, mint-once latch held).
  - `tombstoned_slots_are_never_recycled`: a revoked slot stays a
    tombstone — `register_device` on the same handle is refused, so no
    reused handle can inherit stale window/queue/mint state.
  - `disarm_queue_idempotent_and_selective`: selective disarm clears only
    the named arm and a second disarm is a no-op.

## Bugs found and fixed (kernel/src/virtio/handoff.rs, kernel/src/syscall/mod.rs)

1. **Stale window + armed-queue records survived a driver-initiated
   device reset** (`SYS_VIRTIO_SET_STATUS` status = 0). The hardware
   reset destroys all device-side programmed state, but the kernel
   records outlived it: a later `record_window` wedged on
   `OrderingViolation` (single-live-window invariant), re-setup wedged on
   `AlreadyConfigured`, and `SYS_VIRTIO_NOTIFY` could still target the
   stale doorbell offset. Fix: new `virtio::handoff::device_reset` —
   clears the armed-queue records unconditionally (they describe
   hardware state the reset erased regardless of unmap outcome), then
   retires the window with the same lawful order as the DMA_UNMAP arm:
   on `iommu-program` the backend `unmap_domain_iova` + global IOTLB
   flush must commit before the record drops, and a failed unmap keeps
   the record and reports `OrderingViolation` (never drops evidence of a
   possibly-live translation); on the software-record arm the record
   removal is the invalidation. Wired in `SYS_VIRTIO_SET_STATUS` after
   the hardware status write commits, with the device-table lock dropped
   before the bookkeeping call (which re-locks). The status write is not
   rolled back on bookkeeping failure — the reset already happened in
   hardware, so failing closed (`u64::MAX`) is the honest report.
   `handed_off` (mint-once), `active`, and the bound IOMMU domain
   survive — reset is a re-configuration boundary, not a revocation.
2. **`teardown_device` left armed-queue records on the tombstone.**
   Revocation cleared the window but not `entry.queues`, so a tombstoned
   slot still claimed configured queues. Fix: clear the array alongside
   the window before marking inactive.

## Host facade changes (kernel/tests/r01a-host/src/lib.rs)

- `iommu` facade (`iommu-program` only) re-exports `Iova` and gains
  `unmap_domain_iova` / `flush_domain_iotlb` fail-closed stubs —
  `Err(DomainNotFound)`, the same arm a never-programmed domain takes.
  This exercises `device_reset`'s keep-the-record ordering honestly.

## Evidence

`cd / && RUST_MIN_STACK=16777216 cargo test
--manifest-path kernel/tests/r01a-host/Cargo.toml --no-fail-fast --
--test-threads=1`

- `virtio_lifecycle` filter: 18 passed / 0 failed (default);
  20 passed / 0 failed (`--features iommu-program`).
- Full suite, default: 1524 passed / 0 failed / 19 ignored; 19 doctests
  pass.
- Full suite, `--features iommu-program`: 1526 passed / 0 failed /
  19 ignored.
