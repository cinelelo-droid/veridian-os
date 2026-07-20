# Live/Model Semantic Compatibility (rebuilt)

The correct question is no longer "does the live VFS have handle delivery?"
—it does. The matrix now maps live operations/types to model operations/types.

Full matrix: LIVE-MODEL-SEMANTIC-COMPATIBILITY.tsv. Summary:

- Live OfferHandle/ClaimHandle/CancelHandle/ObserveHandleMove/
  AcknowledgeHandleMove/AcknowledgeHandleClaim correspond to the model's
  COPY/MOVE offer, claim, cancel, ACK concepts (partial correspondence; exact
  field-level mapping is D2/D3/D4 work).
- Live IDs (ProcessId, SecurityContextId, handle/delivery IDs) are u64
  newtypes; model IDs are separate newtypes — an explicit ID mapping (D4) is
  required; they must not be conflated.
- Live snapshots are not the model SnapshotDto — a normalized live snapshot
  contract (D3) is required.
- Fault/rollback: live has transactional rollback; model fault points need an
  adapter seam.
