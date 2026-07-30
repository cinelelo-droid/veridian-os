# Replay classification

Replay is classified by the source branch, not by a broad operation label.
Offer transport retries with the same `(source_pid, request_id)` and an
identical payload are `TRANSPORT-IDEMPOTENT-SAME-REQUEST`; the existing
delivery id is returned and no state is written. A different payload with the
same request id is `PAYLOAD-MISMATCH-CONTRACT-VIOLATION`. A new request id is
`SEMANTIC-REEXECUTION-NEW-ID`.

A matching terminal Claim is `TERMINAL-IDEMPOTENT`: `replay_claimed_handle`
rebuilds the existing info read-only. Cancel, Remove, duplicate Bind, and
epoch revoke are not blindly replayable. A committed-with-lost-response is
handled by `SNAPSHOT-RECONCILE-ONLY` where the source can only be observed
through D3. The complete model and adapter-internal opcode catalogue is in
`REPLAY-CLASSIFICATION.tsv`.
