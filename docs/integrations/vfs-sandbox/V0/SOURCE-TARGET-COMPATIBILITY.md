# Source ↔ Target Compatibility (V0.R3 — regenerated on 18-opcode live source)

Regenerated from the FINAL Stage 7G.R1 live source (c04034e). The live wire ABI
has **18 opcodes** (`VfsOpcode` Open=1 … AcknowledgeHandleClaim=18), and the
handle-delivery model is **present in the live source** (`HandleDeliveryId`,
`HandleDeliveryMode`, `HandleDeliveryState`, `HandleDeliveryRecord`). No row
states "12 opcodes" and no delivery concept is marked "absent from live source".

- 18-opcode wire ABI: opcodes 1–12 are POSIX-style file ops; 13–18 are the live
  handle-delivery ops (OfferHandle, ClaimHandle, CancelHandle, ObserveHandleMove,
  AcknowledgeHandleMove, AcknowledgeHandleClaim).
- `delivery ID` and each handle-delivery opcode are `live-present`, not `absent`.
- Kernel/transport rows (transport, cleanup, IDs, epoch, errno) remain
  `adapter-required` and are deferred to the SEPARATELY GATED transport phase.
- Only the model-side bridge (SnapshotDto normalization) remains `absent`,
  scoped to the D-phase validation re-audit.

See SOURCE-TARGET-COMPATIBILITY.tsv for the full machine-readable matrix and
TARGET-VFS-SOURCE-REFERENCES.tsv for the exact target paths/blobs/symbols.
