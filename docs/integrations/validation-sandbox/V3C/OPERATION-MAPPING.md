# Operation Mapping — Model ↔ Live (normative companion to OPERATION-MAPPING.tsv)

Every canonical model operation from
`veridian-vfs-model/src/operations.rs` (12 operations) is contracted to an
exact live entry point at checkpoint `7d459be…`. Machine-readable twin:
`OPERATION-MAPPING.tsv`; governing rules RAC-OP-01..RAC-OP-12.

1. **SetupProcess** (RAC-OP-01) — administrative call to
   `ProcessNamespaceMap::bind_process` (`server.rs:110`) with the mapped
   ProcessId (D4-IF-001) and the deterministic fixture NamespaceId
   (D4-IF-008). Idempotent rebind matches the model arm returning only
   `Success`. Capacity exhaustion (`TooManyNamespaces`) is
   FATAL-INFRASTRUCTURE with a scenario-bound obligation. Commit: single
   slot write (C1). Snapshot: D3-IF-001. Faults: FP-VFS-001, FP-VFS-005.

2. **CleanupProcess** (RAC-OP-02) — `VfsServer::cleanup_process`
   (`server.rs:3671`) returning `CleanupReport` (`server.rs:994`).
   `ProcessNotBound` normalizes to `Success` (idempotent cleanup, per the
   model arm). Irreversible terminal records for cancelled deliveries
   stay snapshot-visible (D3-IF-002/007). Commit: multi-mutation at return
   (C2); intra-cleanup rollback REQUIRES-INSTRUMENTATION (FP-VFS-003).

3. **SetupSecurityContext** (RAC-OP-03) — `security::create_context`
   (`security.rs:506`; shared/private wrappers :532/:541). The live
   monotonic allocation (`next_id`, `security.rs:512-520`) is recorded
   under the model fixture label via D4-IF-002. Commit: paired slot+counter
   (C3). **Rollback: the current public API exposes NO slot/counter
   rollback** — the V3C claim that the adapter rolls back because the call
   is synchronous was invalid and is removed; FP-VFS-003 rollback is
   REQUIRES-INSTRUMENTATION (future transactional `create_context` or
   checkpoint/restore at `security.rs:512-520`); the adapter MUST NOT
   access or restore `SecurityContextMap` internals; until the
   instrumentation exists this fault point is not testable. Snapshot:
   D3-IF-003. Faults: FP-VFS-001/003/005.

4. **RemoveSecurityContext** (RAC-OP-04) —
   `VfsServer::remove_security_context`. `Busy` is a model outcome here
   (live deliveries referencing the context); `NotFound` on replay is a
   CONTRACT-VIOLATION (model ordering). Snapshot: D3-IF-003/005. Faults:
   FP-VFS-001/002/005.

5. **InsertHandle** (RAC-OP-05) — fixture injection via
   `VfsClient::register_handle_as_fd` (`client.rs:940`). Model outcomes
   `AlreadyExists`, `NotFound`, `Success`. The model `object: u64` field
   has no live counterpart and is ignored under IF-OBJECT **blocked on
   D4-IF-010** (exact named dependency). fd allocation is deterministic
   per D4-IF-006. Snapshot: D3-IF-004.

6. **OfferCopy** (RAC-OP-06) — `VfsClient::offer_handle` (`client.rs:328`)
   → wire opcode `OfferHandle` (=13) with `OfferHandleRequest`
   (`ipc.rs:1105`: header, source_handle, target_pid, requested_rights,
   delivery_mode=Copy, reserved) → `VfsServer::handle_offer_handle`
   (`server.rs:4915`) → `OfferHandleResponse{delivery_id}` mapped to
   `DeliveryCreated`. Live error mapping: NotFound/PermissionDenied/
   BadHandle/TooManyOpenFilesGlobal/InternalError → same-name outcomes
   (the model arm's exact set); Busy/Unsupported/InvalidInput →
   CONTRACT-VIOLATION. Commit: server record insertion + id advance (C3);
   client two-phase pre-commit rollback only. Snapshot: D3-IF-005. IDs:
   D4-IF-004/005/007/003.

7. **OfferMove** (RAC-OP-07) — `VfsClient::offer_handle_move`
   (`client.rs:408`; recovery path `recover_handle_move_offer`
   `client.rs:443`) → `OfferHandle` with delivery_mode=Move. Adds the
   model `AlreadyExists` outcome for conflicting pending moves. Source
   handle activation becomes pending-move (snapshot D3-IF-006).
   Otherwise as OfferCopy.

8. **ClaimDelivery** (RAC-OP-08) — `VfsClient::claim_handle`
   (`client.rs:494`) → `ClaimHandleRequest{delivery_id}` (`ipc.rs:1123`)
   → `handle_claim_handle` (`server.rs:4958`) →
   `ClaimHandleResponse{handle, flags, granted_rights, mode}` mapped to
   `HandleClaimed`. `Revoked` covers stale-epoch claims (RAC-OUT-04,
   D4-IF-003). BadHandle/Busy → CONTRACT-VIOLATION. Terminal record
   visibility D3-IF-007.

9. **CancelDelivery** (RAC-OP-09) — `VfsClient::cancel_handle`
   (`client.rs:588`) → `CancelHandleRequest{delivery_id}` (`ipc.rs:1141`)
   → `handle_cancel_handle` (`server.rs:4984`; state transitions
   `server.rs:1799/1813`). Terminal `Cancelled` record persists;
   Move-mode source handle activation restored. Snapshot D3-IF-005/006/007.

10. **BindProcessContext** (RAC-OP-10) — `security::bind_process_context`
    (`security.rs:694`; rebind `security.rs:716`). `NotFound` is a model
    outcome; duplicate bind (`AlreadyExists`) is CONTRACT-VIOLATION —
    rebinding uses the explicit rebind path. Snapshot D3-IF-008.

11. **SetProcessCreds** (RAC-OP-11) —
    `VfsServer::update_process_credentials`. Idempotent overwrite:
    repeated identical sets compare equal (model arm returns
    NotFound/Success). Snapshot D3-IF-008.

12. **RevokeContextEpoch** (RAC-OP-12) — `security::bump_epoch`
    (`security.rs:623`; read via `current_epoch` `security.rs:646`).
    Post-revoke live epoch MUST equal the model `context_epochs` value
    (D3-IF-009). Non-idempotent: replay increments again →
    CONTRACT-VIOLATION. Stale-holder observation follows RAC-ACT-04 /
    D4-IF-003 (catalogue named, not invented).

## Structural guarantees (verifier-checked)

- all 12 model operations present, none extra (check C1);
- the three mapped opcodes (OfferHandle, ClaimHandle, CancelHandle) plus
  the 15 policy-table opcodes cover all 18 live opcodes exactly (C2);
- every row carries commit/rollback and fault classifications (C5);
- every snapshot/id dependency resolves to a D3-IF/D4-IF interface row
  (C8/C9); all cited source paths/lines exist at the pinned commits (C11).
