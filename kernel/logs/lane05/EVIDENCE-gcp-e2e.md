# Lane-05 r4 — GCP end-to-end guest↔host round-trip evidence

Host-test-level proof that a request emitted through the host channel's
outbound tracker is admitted by the guest-side inbound ledger, executed
through the guest's canonical commit points, and correlated back through
the host inbound path — updating both ledgers on one correlation id.

## The gap this closes

Prior coverage proved the halves, not the loop:

- `channel_send_request_emits_wire_frame_and_response_admits` scripts the
  peer's response bytes by hand — the guest side is a byte source, not a
  state machine.
- `phase5-gcp-adapter/tests/adapter.rs::component_start_round_trip_over_stream`
  runs both ledgers but bypasses `GuestChannel` (no TX queue, no `feed_rx`,
  no channel admission counters).
- The shipped guest counterpart (`kernel/payloads/linux/agent/vgcp_agent.c`)
  answers HELLO and probes EXEC_COMMAND only — it has no request/response
  ledger, and no Rust guest crate exists to reuse.

## What was wired

`GuestPeer` in `kernel/tests/r01a-host/src/gcp_channel_tests.rs` mirrors
the channel's own anatomy on the guest side out of the same production
machines — nothing is mocked:

- `StreamDecoder<CHANNEL_RX_CAPACITY>` — real host→guest reassembly
  (byte-at-a-time feeds and console noise are exercised).
- `Handshake` on a `GuestAgent`-local HELLO — the real GCP-2 session
  machine. Binding mirrors `Admission::bind`'s contract: the wire
  negotiation at this seam is HELLO-only (no NEGOTIATE_VERSION frame is
  ever emitted), so the peer derives the same selection — via
  `receive_negotiation`/`confirm_negotiation`, the guest-side machine
  path; `begin_negotiation` is supervisor-only by the same machine rule.
- `GuestControlPlane` — the production guest aggregate: inbound request
  ledger, outbound tracker, component registry, grant registry.
- `PeerTx` — a bounded guest→host FIFO matching `TxQueue`'s discipline.

The execution policy is the cooperative guest: every admitted request
runs `prepare` → `commit` → `complete(StatusCode::OK)`
(`SHUTDOWN_GUEST` uses `prepare_shutdown`/`commit_shutdown`, whose commit
crosses `Operational` → `ShuttingDown`), and whatever response the ledger
retained — success or canonical rejection — is emitted with
`encode_response_frame` at the session epoch/selected version. Admission
answers (cancel results, tombstone hits) and `DuplicateIdentical` replay
emit the retained response, exactly as the ledger API intends.

### Constraint discovered (not a bug)

`GuestControlPlane::start_initial_epoch` brings up the component and
grant registries alongside the ledgers; each registry fails closed
(`RequestError::FeatureNotNegotiated`) unless its feature bit was
negotiated (`FEATURE_COMPONENT_LIFECYCLE`, `FEATURE_RESOURCE_GRANTS`,
plus `FEATURE_BIDIRECTIONAL_REQUESTS`). So `bound_pair` offers the full
`SUPPORTED_FEATURES` ratified set on both ends — a real guest-agent
bring-up constraint, now documented at `PEER_BASE_FEATURES`.

## Tests added (6) — `gcp_channel_tests::tests`

| Test | What it proves |
|---|---|
| `channel_guest_peer_round_trip_completes_both_ledgers` | Hop-by-hop: host `send_request` → `Pending` record → wire (bytewise, behind console noise) → guest `admitted` → `Completed(OK)` with retained response + component `Running` → wire back → host `Completed(OK)` with the exact retained payload bytes. |
| `channel_guest_peer_requests_correlate_out_of_order` | Two outstanding `START_COMPONENT`s; responses cross in reverse wire order; each lands on its own request-id record. |
| `channel_guest_peer_duplicate_request_replays_response` | Byte-identical request retransmission → guest `DuplicateIdentical` replays the retained response → host tracker counts `duplicate_responses`, never a second completion. |
| `channel_guest_peer_response_past_deadline_is_late` | Out-of-window rejection: host `tick` expires the deadline → record `OutcomeUnknown`; the guest's well-formed answer is then `LateResponse` — recorded, never reopening. |
| `channel_guest_peer_refusal_response_crosses` | Guest-side semantic refusal (`STOP_COMPONENT` on a never-started instance) → ledger retains `Rejected(UNKNOWN_HANDLE)` → that rejection crosses and completes the host record `Completed(UNKNOWN_HANDLE)` rather than hanging. |
| `channel_guest_peer_shutdown_round_trip_closes` | `SHUTDOWN_GUEST` committed through the session boundary (`Operational` → `ShuttingDown`), canonical echo response completes the host record, guest `close()` → `Closed`. |

`bound_pair` additionally asserts the symmetric operational binding:
identical epoch/selected version/features, and mirrored instance-id +
session-nonce pairing — the identity response correlation depends on.

## Verification

- `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml gcp`
  (run from `/tmp`): **67 passed, 0 failed** — 61 pre-existing `gcp`
  matches + 6 new + `gcp_exec` set unchanged.
  Log: `kernel/logs/lane05/r01a-host-gcp-e2e.txt`.
- `cargo check -p veridian-kernel`: clean (pre-existing warnings only).
- No production source was modified — the seam was already complete in
  `channel.rs`/`state.rs`; the missing piece was the host-test wiring.
