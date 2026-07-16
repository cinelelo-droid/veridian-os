# ADR-0001: CPtr identity and slot reuse

## Status

Provisional.

## Context

R0.1B initially classified reuse of a CNode slot as `CAP-003 Violated`: a
capability A was removed, the slot was reused for B, and the same numeric CPtr
then resolved B. This ADR adjudicates whether that observation is an authority
failure or the normal namespace contract.

## Current semantics

`CPtr` is `u64` (`kernel/src/cap/capability.rs`) and is decoded by
`CapabilitySpace::lookup_slot_cap` as a guarded radix path rooted in the
caller's CSpace. It is a slot address, not a capability-object identity or a
cross-process identifier. Equal numeric CPtrs resolve independently under
different root CNodes.

A caller can change a slot only through an authorized CNode capability with
`WRITE`; source derivation additionally requires `GRANT`. Syscall helpers
resolve CPtrs immediately into cloned `Capability` values. `MessageRegisters`,
`PendingIpc`, `Tcb::cspace_root`, and `Tcb::fault_handler` retain capabilities
or thread indices, not a CPtr for later lookup.

## Threat scenarios

| Scenario | Result |
| --- | --- |
| Owner reuses own slot A to B | Expected namespace update; the CPtr denotes the slot and resolves B. |
| Different CSpaces use equal CPtr | Isolated by explicit root CNode; no global CPtr cache exists. |
| IPC source changes after send validation | Snapshot semantics: `resolve_ipc_send_caps` clones A, so commit receives A, not replacement B. |
| Source revoke before IPC commit | Transaction rejects the invalid CDT node; no receiver slot is made visible. |
| Destination occupied before commit | CAP_SPACE lock and transaction validation reject the transfer without overwrite. |

## Evidence

The real-module host tests in `kernel/tests/r01a-host` exercise CSpace, CNode,
and CDT directly: `pending_ipc_uses_a_capability_snapshot_not_a_later_source_slot_value`,
`pending_ipc_rejects_a_snapshot_revoked_before_commit`,
`ipc_transaction_detects_a_destination_conflict_without_overwrite`, and
`equal_cptr_values_are_resolved_within_the_selected_cspace_only`.

## Options considered

### A. Snapshot of resolved capability

Accepted for IPC preparation. The message stores resolved `Capability` values;
the commit revalidates CDT state before deriving receiver caps.

### B. Transactional slot reservation

Accepted for ordinary IPC destination slots through validation and commit under
CAP_SPACE. A wider reservation protocol is not required by the observed
single-lock transaction.

### C. Internal generation-safe reference

Not currently required for CPtr. Future internal structures that retain an
identity across unlock/reuse must use an index-plus-generation reference rather
than a CPtr re-resolution.

### D. Generation-aware public CPtr

Rejected for current ABI. No authority trace shows an untrusted caller gaining
an authority it lacked; changing the public CPtr encoding would therefore be a
disproportionate ABI break.

## Decision

Treat CPtr reuse as expected slot semantics. CAP-003 is split into CSpace
isolation, snapshot, transaction-conflict, revoke, and internal-reference
properties. A userland service that needs persistent object identity must own a
separate lifecycle or generation protocol above CPtr slot semantics.

## Consequences

The kernel makes no promise that a CPtr remains bound to the same capability
object after an authorized slot mutation. It does promise that CPtr resolution
uses the authorized caller CSpace and that current IPC preparation does not
silently re-resolve a changed source slot.

## Rejected alternatives

Classifying ordinary owner-controlled slot replacement as stale authority would
conflate namespace addressing with object identity. A public CPtr ABI v2 is
deferred until an authority trace requires it.

## Migration implications

None for the public ABI. Internal persistent references added in future must
document their reuse/lifecycle rules and use generation validation where slot
indices alone are insufficient.

## Tests

Run the isolated host harness outside workspace `build-std` configuration:

`cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml -- --test-threads=1`

## Open questions

SharedFrame map/unmap remains outside the ordinary capability transaction and
needs its own side-effect-safe protocol. Runtime execution of the real registry
self-test remains a separate validation gate.
