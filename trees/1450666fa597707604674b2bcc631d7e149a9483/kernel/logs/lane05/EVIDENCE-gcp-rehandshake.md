# Lane 05 — GCP session re-handshake across teardown

## Claim under test

> A NEW session after teardown. Nobody proved that
> `HELLO → teardown → fresh HELLO → new epoch → clean ledgers` works.
> If stale state leaks across sessions (retained responses,
> tombstones, correlation ids, epoch counters), reconnect is broken —
> a real availability defect for any guest-restart flow.

## What the tests establish

Six new adversarial tests in
`kernel/tests/r01a-host/src/gcp_channel_tests.rs`, all driven over
real encoded wire bytes through the existing
`GuestChannel ↔ GuestPeer` harness — no mocks, no ledger bypass:

| Test | Scenario | Verdict |
|---|---|---|
| `channel_guest_peer_rehandshake_after_teardown_new_epoch_is_clean` | Full lifecycle: HELLO → Ready → 3 round trips + `SHUTDOWN_GUEST` → `Closed` + host `fail()` → fresh pair at epoch+1 | New epoch distinct on **every** machine (handshake, inbound/outbound ledgers on both ends); zero old-session ids resolvable in any new ledger; component registry cleared; correlation ids restart at `1` (epoch-scoped `RequestKey` makes reuse safe); new session round-trips normally. |
| `channel_guest_peer_old_session_frames_refused_after_rehandshake` | Replay captured old-session request + response frames verbatim into the fresh session | Old request → `InvalidEpoch` before ledger lookup (no record, silent — no fabricated answer). Old response → `StaleResponse` before correlation. Old-epoch guest→host request → `InvalidEpoch`, no record. Same numeric id at the new epoch → fresh work (`epoch` scopes the key). |
| `channel_guest_peer_pending_at_teardown_old_epoch_response_refused` | Teardown mid-flight: pending outbound → `TransportLost`; new session; replay the answer the dead session produced | Refused `StaleResponse` before correlation; new record (same numeric id, new epoch) stays `Pending`, then completes on the new session's own answer. Zero contamination. |
| `channel_guest_peer_double_teardown_and_teardown_during_hello` | `fail()` ×2 from `Init` and `HelloSent`; peer `disconnect` ×2; HELLO at `Reconnecting`; `Closed` terminality | `fail()` idempotent+terminal, refuses re-arm, a post-teardown HELLO is counted and refused (`negotiation_errors`, `hello_accepted` unchanged). Guest mirror: HELLO at `Reconnecting` → refused until `transport_ready`; `Closed` never reopens (identical HELLO → `DuplicateIdentical` no-op, different identity → `ConflictingHello`). |
| `channel_guest_peer_same_epoch_reconnect_resumes_retained_session` | Same-machines transport flap: `Operational → disconnect → Reconnecting → transport_ready → re-HELLO` at the **same** epoch | `resume_same_epoch` rebinds on the identical binding — retained records survive by design. Impostor supervisor nonce → `ConflictingHello`. Identical re-request → `DuplicateIdentical` replays retained response; the *fresh* host tracker refuses the replay `OrphanResponse` until it re-sends the id, then completes idempotently. Orphaned components honestly degrade to `ReconciliationRequired`. |
| `channel_guest_peer_epoch_reset_rehandshake_starts_clean` | Same-machines `RESET_EPOCH` commit: `Operational → ResetProposed → ResetCommitted → transport_ready → re-HELLO` at epoch+1 | Bare new-epoch HELLO at a bound session → `FutureEpoch` (epoch is a handshake commitment, not a wire frame). After commit+rehandshake, `start_new_epoch` clears records/tombstones/registries; id space restarts; same-id request at new epoch admits as NEW work (fresh admit, not dedup — proves nothing retained); registry rebuilt by re-execution. |

## Harness changes (test-only)

- `local_hello_at` / `peer_hello_at`: epoch-parameterized HELLO
  constructors; `local_hello`/`peer_hello` remain as `EPOCH` wrappers.
- `bound_pair_at(epoch, extra_features)`; `bound_pair` wraps at `EPOCH`.
- `GuestPeer::{disconnect, reconnect, commit_epoch_reset}`: guest-side
  transport-loss / re-arm / reset-commit primitives over the real
  `Handshake` + `GuestControlPlane` APIs (`session.disconnect`,
  `transport_ready`, `receive_reset` + `commit_reset_ack_sent`,
  `plane.on_disconnect`).
- `GuestPeer::bind`: picks the plane entry point by ledger epoch —
  `start_initial_epoch` (fresh), `resume_same_epoch` (same epoch),
  `start_new_epoch` (committed reset) — mirroring how a real agent
  reconciles a re-bound session.
- `rehandshake()`: the bilateral HELLO exchange factored for reuse on
  peers whose machines survived teardown.

## Production defects found

**None.** Every refusal lands exactly where the spec requires —
epoch guards fire *before* record lookup on both hops
(`validate_request_meta` → `InvalidEpoch`;
`validate_response_meta` → `StaleResponse`), `start_new_epoch` clears
ledgers + tombstones + registries and resets the allocator to id 1,
`resume_same_epoch` retains by design and revalidates the full
binding (`BindingMismatch` on drift), and `Closed`/`Failed` are
terminal on every machine. No changes under `kernel/src/guest_control`
were needed.

## Environment / commands

Run from a neutral cwd (`/tmp`) because the in-tree `.cargo/config`
poisons builds:

```
cargo test --manifest-path <repo>/kernel/tests/r01a-host/Cargo.toml gcp
cargo test --manifest-path <repo>/kernel/tests/r01a-host/Cargo.toml gcp --features gcp-exec
cargo check --manifest-path <repo>/Cargo.toml -p veridian-kernel
```

## Results

| Configuration | Result |
|---|---|
| `cargo test gcp` (default features) | **86 passed; 0 failed** (was 80; +6 new) |
| `cargo test gcp --features gcp-exec` | **117 passed; 0 failed** (was 111; +6 new) |
| `cargo check -p veridian-kernel` | clean (480 pre-existing warnings) |

Channel-focused count: `gcp_channel` filter — **68 passed; 0 failed**
(was 62; +6 new).

Note: `cargo test -p veridian-kernel` cannot compile on host — the
kernel is a `no_std` binary (`E0433 could not find virtio`,
`E0152 duplicate lang item panic_impl`). Pre-existing platform
limitation, unrelated to this change; the r01a-host crate is the
host-test seam. Transcript retained for completeness.

## Transcripts

- `kernel/logs/lane05/TRANSCRIPT-gcp-rehandshake-default.txt`
- `kernel/logs/lane05/TRANSCRIPT-gcp-rehandshake-gcp-exec.txt`
- `kernel/logs/lane05/TRANSCRIPT-gcp-rehandshake-check.txt`
- `kernel/logs/lane05/TRANSCRIPT-gcp-rehandshake-kernel.txt`

## Files changed

- `kernel/tests/r01a-host/src/gcp_channel_tests.rs` — +817/−10:
  epoch-parameterized HELLO constructors, `bound_pair_at`,
  `GuestPeer` disconnect/reconnect/reset primitives, epoch-aware
  `bind`, `rehandshake` helper, six new tests.

No production code changed. `_integration` untouched.
