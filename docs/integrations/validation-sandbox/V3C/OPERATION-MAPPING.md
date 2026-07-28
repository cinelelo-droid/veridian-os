# Operation Mapping Ã¢â‚¬â€ Model Ã¢â€ â€ Live (normative companion to OPERATION-MAPPING.tsv, corrected in V3C.R3)

Every canonical model operation from
`veridian-vfs-model/src/operations.rs` (12 operations) is contracted to an
exact live entry point at checkpoint `7d459beÃ¢â‚¬Â¦`, verified from the
committed `SOURCE-SURFACE.json` entry points. Machine-readable twins:
`OPERATION-MAPPING.tsv`, `LIVE-ENTRY-POINT-SURFACE.tsv`,
`OPERATION-FAULT-BINDING.tsv`, `OPERATION-TRANSACTION-SURFACE.tsv`.

1. **SetupProcess** (RAC-OP-01) Ã¢â‚¬â€ `ProcessNamespaceMap::bind_process`
   (server.rs:110-128). Idempotent rebind (existing slot updated) matches
   the model arm returning only `Success`. Only error: `TooManyNamespaces`
   (scenario-bound). C1 single slot write. Faults: 001, 005 (004
   collapses into 005).

2. **CleanupProcess** (RAC-OP-02, RAC-CLN-01) Ã¢â‚¬â€ `VfsServer::cleanup_process`
   (server.rs:3671-3778). The body returns `Ok(CleanupReport)` and produces
   **NO `ProcessNotBound` and NO `InternalError` returns** (the V3C draft
   mapping is removed). Delivery cancellations commit per-delivery in
   phase 0B before the failure barrier; `failed_delivery_cancellations
   != 0` Ã¢â€ â€™ early `Ok(report)` (partial state). Frozen policy:
   complete-success precondition Ã¢â‚¬â€ nonero failure counts are
   FATAL-INFRASTRUCTURE; cleanup of an unknown pid is a no-op Success with
   a zero-count report (unbound flags false). Report fields classified
   per IGNORED-FIELDS (COMPARE/NORMALIZE, not wholly ignored). C2
   multi-mutation. Faults: 001, 003 (R-I, failure-barrier window), 005
   (004 collapses into 005).

3. **SetupSecurityContext** (RAC-OP-03) Ã¢â‚¬â€ `security::create_context`
   (security.rs:506-526; wrappers :532/:541) via
   `VfsServer::process_security_mut -> context_table_mut`. Verified write
   order: `next_id` advance FIRST, `entries[idx]` insertion SECOND. The
   live monotonic allocation is recorded under the model fixture label via
   D4-IF-002. **Rollback: the current public API exposes NO slot/counter
   rollback** Ã¢â‚¬â€ the V3C claim that the adapter rolls back because the call
   is synchronous was invalid and is removed; FP-VFS-003 rollback is
   REQUIRES-INSTRUMENTATION (future transactional `create_context` or
   checkpoint/restore at security.rs:506-526); the adapter MUST NOT access
   or restore `SecurityContextMap` internals; until the instrumentation
   exists this fault point is not testable. C3 paired mutation. Snapshot:
   D3-IF-003. Faults: 001, 003 (R-I), 005 (004 collapses into 005).

4. **RemoveSecurityContext** (RAC-OP-04) Ã¢â‚¬â€
   `VfsServer::remove_security_context` (server.rs:2408-2438). Genuine
   reference-check admission (bindings, open handles, delegations,
   pending deliveries Ã¢â€ â€™ `Busy`); `NotFound` from `remove_context_unchecked`.
   `Busy` is the model outcome when references remain. Faults: 001, 002
   (R-I), 005 (004 collapses into 005).

5. **InsertHandle** (RAC-OP-05, RAC-LIVE-01) Ã¢â‚¬â€ **BLOCKED-ON-LIVE-SURFACE**.
   The V3C mapping to `VfsClient::register_handle_as_fd` was invalid and
   is removed: that method is `#[cfg(test)]` (client.rs:940-951), takes
   `(handle, flags, mode)` Ã¢â‚¬â€ NO pid/rights/object Ã¢â‚¬â€ creates ONLY a
   client-side FD, establishes NO server/open-file/driver state, and
   returns `InvalidFd`/`AlreadyExists` only. The contract freezes exactly
   one future production-compiled fixture transaction,
   `VfsServer::ValidationVfsFixtureHarness::install_handle(pid, object_ref, rights, flags,
   mode) -> VfsResult<ValidationFixtureInstall { handle, client_fd }>`
   (full specification in LIVE-ENTRY-POINT-SURFACE.md): atomically
   establishes server OpenFileEntry + driver state + ownership + rights +
   client FD + D4 registrations; errors NotFound / AlreadyExists
   (replay-sensitive, matches the model arm) / TooManyOpenFilesGlobal /
   InternalError; four-stage ordered writes; REQUIRES-INSTRUMENTATION
   rollback; C3 multi-resource. Using `register_handle_as_fd` or any
   `#[cfg(test)]` item as this operation is FORBIDDEN. Faults: 001, 002
   (R-I), 003 (R-I), 005 (004 collapses into 005).

6. **OfferCopy** (RAC-OP-06, RAC-REPLAY-01, RAC-TX-01) Ã¢â‚¬â€
   `handle_offer_handle` (COPY) Ã¢â€ â€™ `offer_delegated_handle_with_request`
   (server.rs:2660-2823; handler 4915-4956). Admission: delegability,
   `find_offer` replay dedup, DELEGATE_HANDLE/RECEIVE_HANDLE,
   `lookup_handle`, no re-delegation, rights subset, target context/epoch.
   Transaction: three prepare previews Ã¢â€ â€™ `driver.duplicate_handle` (LAST
   FALLIBLE) Ã¢â€ â€™ three infallible commits (open_files + delegation +
   delivery record; `commit_prepared_allocation` server.rs:1870-1880:
   `records[idx]` THEN `next_id`). **Replay:** same `(source_pid,
   request_id, identical payload)` Ã¢â€ â€™ existing `delivery_id`, NO second
   mutation (find_offer, server.rs:2675-2683); same request_id with
   different payload Ã¢â€ â€™ `InternalError`/CONTRACT-VIOLATION; new request_id
   Ã¢â€ â€™ new operation. Outcomes per the model arm set (NotFound,
   PermissionDenied, BadHandle-class, TooManyOpenFilesGlobal,
   InternalError, DeliveryCreated). C3. Faults: 001, 002 (R-I), 003 (R-I),
   004 (R-I, distinct future wire-response hook), 005.

7. **OfferMove** (RAC-OP-07) Ã¢â‚¬â€ `offer_moved_handle_with_request`
   (server.rs:2848-2959). As OfferCopy plus
   `has_pending_move_source Ã¢â€ â€™ AlreadyExists` (model arm outcome) and NO
   delegation table; two commits. Replay rules identical (find_offer,
   server.rs:2858-2866). C3. Faults as OfferCopy.

8. **ClaimDelivery** (RAC-OP-08, RAC-REPLAY-01) Ã¢â‚¬â€ `handle_claim_handle` Ã¢â€ â€™
   `claim_handle_delivery` (server.rs:3266-3293) Ã¢â€ â€™ `replay_claimed_handle`
   (3295-3366) / `claim_copied_handle` (3368-3490, 2 commits) /
   `claim_moved_handle` (3492-3610, 4 commits). **Replay:** a terminal
   Claimed record claimed again by the correct target returns the existing
   `ClaimedHandleInfo` (read-only, cross-links validated) Ã¢â‚¬â€ **NOT a
   contract violation** (the V3C claim that every second claim is a
   violation is removed); wrong target Ã¢â€ â€™ NotFound; inconsistent terminal
   cross-links Ã¢â€ â€™ InternalError/FATAL-INFRASTRUCTURE. Outcomes:
   HandleClaimed / NotFound / PermissionDenied / Revoked. **C3 for both
   modes** (NOT C1). Faults: 001, 002 (R-I), 003 (R-I), 004 (R-I), 005.

9. **CancelDelivery** (RAC-OP-09, RAC-TX-01) Ã¢â‚¬â€ `handle_cancel_handle` Ã¢â€ â€™
   `cancel_handle_delivery` (Copy path server.rs:3062-3157) Ã¢â€ â€™
   `cancel_moved_handle` (Move path server.rs:3198-3264). **Separate
   transaction rows:** Copy = driver close + target open-file removal +
   delegation removal + delivery cancellation (4 commits); Move = driver
   close + target open-file removal + terminal delivery transition
   (3 commits). **C3 for BOTH modes** Ã¢â‚¬â€ NOT C1 (multiple independent live
   resources; no source-backed atomicity primitive exists; a future
   primitive would itself be marked REQUIRES-INSTRUMENTATION). Second
   cancel surfaces NotFound-class as a natural outcome, not a violation.
   Faults: 001, 002 (R-I), 003 (R-I), 004 (R-I), 005.

10. **BindProcessContext** (RAC-OP-10) Ã¢â‚¬â€ composed operation
    `BIND-PROCESS-CONTEXT-001`, ending at the actual direct method
    `ProcessSecurityBindingTable::bind_process_context`
    (security.rs:694-714). The composed sequence checks the namespace-bound
    process, resolves the context, checks duplicate pid binding, then calls
    the direct method. Priority is `NotFound` (process), `NotFound`
    (context), `AlreadyExists` (duplicate), `InternalError` (full table),
    then `Ok(())`. The direct method itself has no `NotFound` branch. C3
    applies to the composed precheck/write boundary; concurrent mutation is
    blocked pending a validated atomic surface. Faults: 001, 002/003 future
    instrumentation, 005.

11. **SetProcessCreds** (RAC-OP-11) Ã¢â‚¬â€ `VfsServer::update_process_credentials`
    (server.rs:2240-2246; bind :2231-2237 when establishing). Idempotent
    overwrite. C1. Faults: 001, 005 (004 collapses into 005).

12. **RevokeContextEpoch** (RAC-OP-12) Ã¢â‚¬â€ `VfsServer::revoke_security_context`
    (server.rs:2386-2393) Ã¢â€ â€™ `bump_epoch` (security.rs:623-639; read via
    :646). Post-revoke epoch MUST equal the model value (D4-IF-003; stale
    catalogue BLOCKED-ON-D4). Not idempotent (replay Ã¢â€ â€™ CONTRACT-VIOLATION).
    C1; no epoch restore in the public API (REQUIRES-INSTRUMENTATION).
    Faults: 001, 005 (004 collapses into 005).

## V3C.R3 closure overrides

The authoritative InsertHandle binding is `ValidationVfsFixtureHarness::install_handle<T: VfsTransport>(&mut self, server: &mut VfsServer, client: &mut VfsClient<T>, ids: &mut dyn ValidationVfsIdRegistry, pid: ProcessId, model_object: ModelObjectId, rights: VfsRights, flags: OpenFlags, mode: FileMode) -> VfsResult<ValidationFixtureInstall>`; all server, client, transport and D4 owners are explicit. `model_object` is D4-IF-010 dependent and part of duplicate detection. The lifecycle and ordered compensation are defined in `INSERT-HANDLE-FUTURE-SURFACE.tsv`.

The source-correct BindProcessContext sequence and SetProcessCreds aliasing are defined in `COMPOSED-OPERATION-SURFACE.tsv`; replay, receipt lifecycle and cancellation branches are authoritative in their R3 tables.

## Structural guarantees (verifier-checked)

- all 12 operations present, none extra (C1); 12/12 live entry points
  exact from SOURCE-SURFACE (C18); no `#[cfg(test)]` method presented as
  production (C18);
- 18/18 opcodes covered (C2); 40/40 errors exactly once (C3); 12/12
  outcomes covered (C4);
- fault sets equal across all four surfaces (C17); canonical labels exact
  (C17); replay markers source-backed and consistently classified (C19);
- transaction classifications match ordered writes, mode rows present,
  multi-resource rows never C1 (C20);
- cleanup semantics source-exact (C21); critical symbol references
  verified by span identity from SOURCE-SURFACE (C22).
