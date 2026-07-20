> HISTORICAL / NON-AUTHORITATIVE — describes the BASE (8babec, phase-4h) only.
> Superseded by STAGE7G-FINAL-SEMANTIC-INVENTORY.md (18 opcodes, handle delivery).

# Stage 7G.R1 Semantic Inventory

Canonical source: `/mnt/c/Users/leo1l/veridian-vfs-stage7g-r1-authoritative` @ `8babec25`.

## Architecture

The recovered source is a **POSIX-style, capability-based, userland VFS
protocol** — NOT a handle-delivery system.

- no_std first, zero external dependencies (only `core`), no mandatory heap.
- Client/server over an abstract transport (`VfsTransport`), with in-process
  and mock transports for testing.
- Wire protocol: `VfsMessageHeader` / `VfsReplyHeader` + `VfsOpcode`.
- Transactional rollback on driver/OFD-table failure.

## Wire opcodes (VfsOpcode)

```
Open=1 Close=2 Read=3 Write=4 Seek=5 Stat=6 ReadDir=7
Create=8 Mkdir=9 Unlink=10 Rename=11 Rmdir=12
```

## Verified symbols

| Symbol | Present | Notes |
|---|---|---|
| VfsServer | yes (1 def, 87 refs) | server.rs |
| VfsClient | yes (1 def, 94 refs) | client.rs, generic over VfsTransport |
| OfferHandle | NO | not part of this source |
| ClaimHandle | NO | not part of this source |
| CancelHandle | NO | not part of this source |
| ObserveHandleMove | NO | not part of this source |
| AcknowledgeHandleMove | NO | not part of this source |
| AcknowledgeHandleClaim | NO | not part of this source |
| PendingDelivery | NO | not part of this source |
| ClaimResolving | NO | not part of this source |

The handle-delivery symbols searched by Validation V3A belong to the
validation model (`veridian-vfs-model`), not to this live VFS source.

## Security / lifecycle behavior

- `epoch`: 140 refs — security epochs and explicit handle revocation (phase 4G).
- `security_context`: 56 refs — credentials / capability-aware authorization (4F).
- `rights`: 602 refs — rights checks throughout.
- `capability`: 25 refs — attenuated capability delegation (phase 4H).
- Stale handle rejection, handle overflow policy (phase 4D).
- `generation`: 1 ref (stale-handle generation is epoch-based here).

## std/no_std/alloc / unsafe

- `#![no_std]` in lib.rs and fs_mock.rs; no `extern crate alloc`; minimal
  Vec/String use (7 refs, non-core paths).
- `unsafe`: 5 refs, all in comments/doc — no actual unsafe code.

## Key finding

The live VFS and the validation model use **different abstractions**:
live = POSIX ops + capabilities; model = handle-delivery (COPY/MOVE offer,
claim, cancel, ACK). Bridging them is precisely the D2/D3/D4 work.
