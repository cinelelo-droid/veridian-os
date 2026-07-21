# Live ↔ Model Field-Level Compatibility (V0.R4)

Field-level expansion of `LIVE-MODEL-SEMANTIC-COMPATIBILITY.tsv` for the six
live handle-delivery operations (opcodes 13–18), plus the bounded
pending-delivery table row and the three blocked D-bridge rows.

**Plane B remains BLOCKED.** This matrix documents compatibility only; it
imports NO validation model code and NO root test into V0 or VFS-1A.

## Authoritative references

- Live source (canonical freeze): commit
  `c04034e238a4b1acb800988eaacff9fd91543059`, tree
  `3a350c5bd48b3025d849ce2c6793c30bebeafbb3`, production layout
  `crates/veridian-vfs-core` (package `veridian-vfs-proto`):
  `src/ipc.rs@f955166e` (opcode enum @110, mode/status constants @1097-1101,
  delivery request/response structs @1105-1205), `src/server.rs@c89d35a6`
  (handle_offer_handle @4916, handle_claim_handle @4960, handle_cancel_handle
  @4986, claim_handle_delivery @3266, cancel_handle_delivery @3062,
  prepare/commit removal @1359/@1398/@1097, Phase-0A snapshot @3674),
  `src/security.rs@21345d99` (HandleDeliveryId @139,
  VFS_MAX_HANDLE_DELIVERIES=128 @157, HandleDeliveryMode/State/Record
  @160-191), `src/types.rs@b230fc12`, `src/error.rs@761edf69`.
- Model (reference only, NOT imported): `veridian-validation-sandbox`
  @`c9b88a7599fa9468bd619fd1eb3ba2465686fba9`,
  `crates/veridian-vfs-model/src/operations.rs@e0ab5d25` (OfferCopy/OfferMove/
  ClaimDelivery/CancelDelivery; VfsOutcome), `entities.rs@44873691`
  (ProcessId/SecurityContextId/SecurityEpoch/VfsHandle/HandleDeliveryId/
  VfsRights; mode Copy=1/Move=2 and state Pending=1/Claimed=2/Cancelled=3 —
  discriminants equal to the live wire constants), `sut_model.rs@0fb0881f`,
  `crates/veridian-validation-cli/src/dto.rs@3caac1a1` (VfsSnapshotDto @191,
  HandleDeliveryRecordDto @214).

## Per-op summary

| op | live input | model input | state transition (live) | success result | status |
|---|---|---|---|---|---|
| OfferHandle=13 | source_handle, target_pid, requested_rights, delivery_mode, request_id | OfferCopy/OfferMove{source,target,handle,rights} | receipt created Pending | delivery_id ≠ 0 | partial |
| ClaimHandle=14 | delivery_id | ClaimDelivery{process,delivery_id} | Pending→Claimed (+MOVE source close) | target handle + rights + mode | partial |
| CancelHandle=15 | delivery_id | CancelDelivery{process,delivery_id} | COPY: receipt+resources removed; MOVE: →Cancelled | header-only | partial |
| ObserveHandleMove=16 | delivery_id, source_handle | NO model operation | read-only | status 1/2/3 | partial |
| AcknowledgeHandleMove=17 | delivery_id, source_handle, terminal status | NO model operation (implicit completion) | sets source_terminal_acknowledged; removes when complete | header-only | partial |
| AcknowledgeHandleClaim=18 | delivery_id, target_handle | NO model operation (implicit completion) | sets target_claim_acknowledged; COPY receipt removed | header-only | partial |

Key live facts now exposed at field level (corrections/additions vs R3):

- live `HandleDeliveryState` has exactly three variants
  (Pending/Claimed/Cancelled); finalization is tracked by the TWO terminal
  booleans `source_terminal_acknowledged` and `target_claim_acknowledged`,
  not by a fourth state. The model has no Observe/ACK operations at all —
  both terminal ACKs are implicit model completion; the adapter must fold
  them in.
- ACK idempotency is exact: retries are idempotent for absent receipts AND
  exact identities; wrong identity is hidden as `NotFound`; pending ACK is
  `Busy`; corrupt cross-links are `InternalError`.
- MOVE Claimed waits for BOTH ACKs in either order; MOVE Cancelled keeps the
  receipt until the source ACK; COPY cancellation has NO terminal receipt.
- error domain: live `VfsError` negative sentinels (NotFound=-1 … Busy=-42,
  Revoked=-43, InternalError=-99, TooManyOpenFilesGlobal=-38,
  InvalidFlags=-25); model `VfsOutcome` is a strict subset plus
  `AlreadyExists`.

## Blocked rows (explicit)

- **D2** fault/rollback seam: live transactional rollback (prepare/commit
  removal, `test_phase4h_rollback_*`) ↔ model fault points
  (veridian-fault-injection). Adapter seam required — BLOCKED.
- **D3** snapshot/observability: live has only the Phase-0A
  pending-delivery snapshot hook; model requires normalized
  `VfsSnapshotDto` — BLOCKED.
- **D4** identity mapping: live and model define distinct nominal
  `ProcessId`/`SecurityContextId` types over the same u64 domain — explicit
  mapping layer required — BLOCKED.

Plane B validation remains BLOCKED until D1–D4 are re-audited. Machine-readable
field matrix: `LIVE-MODEL-FIELD-COMPATIBILITY.tsv`.
