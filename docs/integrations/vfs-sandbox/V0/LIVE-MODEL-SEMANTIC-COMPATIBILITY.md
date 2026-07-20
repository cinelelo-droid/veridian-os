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
