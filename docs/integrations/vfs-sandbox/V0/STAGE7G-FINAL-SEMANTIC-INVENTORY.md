# Stage 7G.R1 FINAL Semantic Inventory (authoritative, from c04034e)

This is the AUTHORITATIVE final inventory. It supersedes the base
(12-opcode) inventory, which is retained only as
STAGE4H-BASE-SEMANTIC-INVENTORY.md (non-authoritative).

## VfsOpcode — 18 variants (source: src/ipc.rs @ c04034e)

```
Open=1 Close=2 Read=3 Write=4 Seek=5 Stat=6 ReadDir=7 Create=8 Mkdir=9
Unlink=10 Rename=11 Rmdir=12
OfferHandle=13 ClaimHandle=14 CancelHandle=15 ObserveHandleMove=16
AcknowledgeHandleMove=17 AcknowledgeHandleClaim=18
```

## Handle-delivery operations 13-18 EXIST

COPY/MOVE offer (OfferHandle), claim (ClaimHandle), cancel (CancelHandle),
observe move (ObserveHandleMove), move ACK (AcknowledgeHandleMove),
claim ACK (AcknowledgeHandleClaim) are all present in the final source.

## Key symbols (source-backed; full detail in STAGE7G-FINAL-SYMBOLS.tsv)

- PendingDelivery states and ClaimResolving states: src/security.rs
- HandleDeliveryMode (Copy/Move), HandleDeliveryState (Pending/Claimed/Cancelled),
  HandleDeliveryRecord: src/security.rs
- Delivery state machine consumer: src/server.rs
- COPY vs MOVE discriminator: HandleDeliveryMode
- generation/epoch: SecurityEpoch (src/security.rs)
- rights: VfsRights (src/security.rs)
- terminal records, rollback boundaries, cleanup, capacity bounds: src/server.rs / src/security.rs
- unsafe: none. no_std, no mandatory heap.

The final source is NOT POSIX-only. The base (8babec) was POSIX-only; the
final adds the six handle-delivery opcodes.
