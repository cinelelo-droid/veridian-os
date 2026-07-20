# Stage 7G.R1 FINAL Semantic Inventory (reconstructed source)

The final source is NOT POSIX-only. It is a POSIX file API PLUS a complete
handle-delivery protocol.

## VfsOpcode — 18 variants (verified)

```
Open=1 Close=2 Read=3 Write=4 Seek=5 Stat=6 ReadDir=7 Create=8 Mkdir=9
Unlink=10 Rename=11 Rmdir=12
OfferHandle=13 ClaimHandle=14 CancelHandle=15 ObserveHandleMove=16
AcknowledgeHandleMove=17 AcknowledgeHandleClaim=18
```

## Handle-delivery symbols (verified present)

```
OfferHandle=156 refs  ClaimHandle=138  CancelHandle=107
ObserveHandleMove=85  AcknowledgeHandleMove=63  AcknowledgeHandleClaim=74
PendingDelivery=23    ClaimResolving=9
```

## Behaviors

- COPY/MOVE offer lifecycle, claim/cancel/ACK lifecycle, pending-delivery
  states, terminal records, generation/epoch (security epochs), stale/replay
  protection, rights + security-context checks, rollback/atomicity, cleanup,
  capacity bounds.
- unsafe: none (comments only). std/no_std: no_std, no mandatory heap.

The earlier V0 claim ("POSIX-only, no handle delivery") applied only to the
BASE (8babec) and is superseded here for the FINAL source.
