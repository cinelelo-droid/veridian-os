# Lane-05 r5 — GCP adversarial coverage evidence

Host-test-level hostile/boundary exercise of the live host↔guest GCP
bridge (`GuestPeer` mirror + `GuestChannel`) over real encoded wire
bytes. Goal: prove the ledger and transport refuse bounded, replay
safely, resync after malformed frames, and never wrap request ids or
telemetry sequence near u64 top-of-space.

All coverage lives in the `Adversarial section` of
`kernel/tests/r01a-host/src/gcp_channel_tests.rs` (13 tests,
lines ~3366–4626). No production file was changed.

## Saturation and bound refusals

- `channel_outbound_window_full_refuses_bounded_not_wrap` — fills all 64
  `OutboundRequestTracker` records through `send_request` (real encoded
  frames on the TX queue). The 65th request is refused
  `ResourceExhausted`; every emitted id is strictly monotonic starting
  at 1 and never wraps; refusing a request allocates no record.
- `channel_inbound_window_full_refuses_bounded` — fills all 64 host-side
  `InboundRequestLedger` records by feeding 64 distinct guest-originated
  request frames through `feed_rx`. The 65th is refused at the bound;
  earlier records are not displaced (fingerprints intact); a
  byte-identical replay of a parked request is still answered as
  `DuplicateIdentical` — the ledger stays reachable after saturation —
  and no refusal produces any response bytes on TX.
- `channel_guest_peer_both_ledgers_fill_and_refuse_at_bounds` — the
  same experiment on the *guest* side of the bridge: 64 requests driven
  host→guest over the wire fill the guest ledger; the 65th is refused;
  the guest's retained terminal responses for the parked requests are
  still replayed for duplicate feeds.

## Replay / duplicate injection at both hops

- `channel_guest_peer_replay_and_conflict_at_both_hops` —
  - Guest inbound: feeding the same request bytes twice is answered by
    replaying the retained terminal response (`DuplicateIdentical`),
    not by re-admitting or re-executing.
  - Same id + different payload → `RequestConflict`, retained record
    untouched, no response emitted for the conflicting frame.
  - Host inbound: feeding the same response bytes twice is counted as
    an identical terminal replay; the completed tracker record does not
    reopen (still `Completed`).
  - Same id + different response → conflict verdict; the first terminal
    answer is retained.

## Malformed / hostile frames mid-stream

- `channel_guest_peer_malformed_frames_resync_without_corruption` —
  interleaves (a) a frame whose declared `total_len` lies about the
  actual bytes, (b) a frame with corrupt session-binding nonce bytes,
  and (c) an oversized/garbage prefix, between valid requests. The
  stream decoder rejects each hostile frame without surfacing it to the
  ledger, resynchronizes on the next valid header, and the channel
  keeps working — subsequent requests still round-trip; ledger and
  tracker contents are byte-identical to the clean run.
- `channel_guest_peer_wrong_epoch_frames_refused_at_both_hops` —
  requests and responses stamped with a wrong epoch are refused
  semantically (epoch guard), producing neither ledger mutation on the
  guest nor tracker progress on the host.
- `channel_guest_peer_conflicting_nonce_hello_teardown_semantics` — a
  HELLO carrying a conflicting nonce/identity is refused at the
  handshake seam; the test also pins the designed divergence between
  the adapter `Negotiation` seam (fail-closed) and the guest GCP-2
  `Handshake` (counts `ConflictingHello`, stays `Operational`).

## Teardown with work in flight

- `channel_guest_peer_response_after_teardown_never_reopens` — after
  `GuestChannel::fail()` terminalizes in-flight records and disconnects
  admission, a response frame delivered later is refused as inactive
  and cannot reopen the terminal record or rebind the session.
- `channel_guest_peer_request_after_guest_shutdown_refused` — after the
  guest's `SHUTDOWN_GUEST` commit crosses `Operational` →
  `ShuttingDown`, new requests are refused and produce no response
  bytes; the host-side record for a refused-at-guest request correctly
  goes `OutcomeUnknown` at its deadline (no fabricated answer crosses
  back).

## Id-space / sequence-floor / deadline edges

- `channel_guest_peer_id_sentinels_refuse_at_every_layer` — request id
  `0` and `u64::MAX` are rejected at every layer that sees them
  (allocator, ledger admission, wire validation); `u64::MAX` surfaces
  under the epoch arm of `validate_request_meta_basic` — fail-closed,
  pinned in a comment since the verdict name is a spec quirk, not a
  bug.
- `channel_telemetry_floor_at_top_of_sequence_space` — heartbeat at
  `MAX_TELEMETRY_SEQUENCE` (u64::MAX-1) is accepted; a second heartbeat
  at the same sequence is an identical-floor duplicate; `u64::MAX` is
  rejected; no wrap.
- `channel_send_deadline_at_top_of_tick_space` — a request emitted with
  a deadline at the top of logical time cannot have its deadline wrap;
  `tick` at `u64::MAX`-1 leaves it pending rather than reporting a
  phantom timeout.
- `channel_guest_peer_handshake_kinds_never_move_the_session` —
  `NEGOTIATE_VERSION`, `RESET_EPOCH`, and unknown control kinds fed
  through the operational path post-Ready do not move the session:
  negotiation outcome, epoch, and admission state are unchanged.

## Bugs found

None. All 13 adversarial tests pass against unmodified production
code. One test-side accounting error was caught during development
(HELLO bytes remain on TX after `ready_channel`; the inbound-saturation
test now compares against that baseline) — not a production defect.

Notable behavior pinned (not bugs):

- HELLO `max_pending_requests: 16` is an advertised hint; the enforced
  bound is the 64-record tables.
- `MAX_PRE_CANCEL_TOMBSTONES` (64) can never bind before the record
  table since every tombstone requires a freed record slot.
- Refused requests emit zero response bytes — the host learns the
  refusal only via deadline expiry (`OutcomeUnknown`), which is the
  honest terminal semantics.

## Verification

From `/tmp` (host target, worktree `veridian-wt/lane05`):

- `cargo test ... gcp` — **80 passed, 0 failed**
  (log: `r01a-host-gcp-adversarial-default.txt`)
- `cargo test ... --features gcp-exec gcp` — **111 passed, 0 failed**
  (log: `r01a-host-gcp-adversarial-exec.txt`)
- `cargo check -p veridian-kernel` — clean (482 pre-existing warnings,
  none from the modified file)

Baseline before this work: 67 default / 98 exec filtered tests at
`7668ab4` (now 80 / 111 — +13 adversarial tests each).
