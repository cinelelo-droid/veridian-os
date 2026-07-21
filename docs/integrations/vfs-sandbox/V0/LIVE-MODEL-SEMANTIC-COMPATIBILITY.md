# Live ↔ Model Semantic Compatibility (V0.R4 — field-level matrix added)

V0.R4 adds `LIVE-MODEL-FIELD-COMPATIBILITY.tsv/.md`: every live delivery
operation (OfferHandle, ClaimHandle, CancelHandle, ObserveHandleMove,
AcknowledgeHandleMove, AcknowledgeHandleClaim) expanded across the full
field-level column set (live/model input fields, actor/security context,
rights, source/target identity, delivery/request IDs, COPY/MOVE discriminator,
generation/epoch, preconditions, state transitions, success result, error
mapping, idempotency/replay, rollback, terminal record, snapshot effect,
fault points, semantic status, adapter work) with exact source/model paths
and blobs. It exposes the D2 (fault/rollback seam), D3 (snapshot/DTO) and
D4 (identity mapping) gaps explicitly as BLOCKED rows. Plane B remains
BLOCKED until D1–D4 re-audit. This matrix imports NO validation model code.

# Live ↔ Model Semantic Compatibility (V0.R3 — expanded per handle-delivery op)

Each of the six live handle-delivery opcodes (13–18) is mapped to its model
operation, with the live delivery ID (`HandleDeliveryId(u64)`) and the live
delivery state transition (`HandleDeliveryState`: Pending → Claimed →
Acknowledged / Cancelled). The bounded pending-delivery table
(`HandleDeliveryRecord[VFS_MAX_HANDLE_DELIVERIES=128]`) is included as a row.

All live↔model rows are `partial` (semantics correspond but IDs/snapshots need a
bridge) except pure-model rows (ProcessId, SecurityContextId, SnapshotDto) which
are `none` and require explicit mapping in the D-phase validation re-audit.

See LIVE-MODEL-SEMANTIC-COMPATIBILITY.tsv for the machine-readable table.
