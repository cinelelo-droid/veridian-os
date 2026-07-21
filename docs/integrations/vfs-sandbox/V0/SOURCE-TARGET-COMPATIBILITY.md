# Source ↔ Target Compatibility (V0.R4 — provenance verified; V0.R3 content below)

V0.R4: every row now cites a VERIFIED target source-reference row
(`R4-TARGET-SOURCE-REFERENCES.tsv`): all 9 paths re-verified by
`git hash-object` + `git rev-parse 84d3340e:<path>` (blob equality) and all 16
symbols re-located at cited lines with visibility confirmed
(`R4-TARGET-SOURCE-REFERENCE-VERIFICATION.md`, log `r4-src-ref-verify`).
The FULL PRE-EXISTING WORKSPACE PACKAGE MATRIX passed (not merely the
veridian-shared probe). Candidate B remains selected; kernel/transport remains
SEPARATELY GATED; validation Plane B remains BLOCKED until D1–D4 re-audit.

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
