# Live Entry-Point Surface (normative companion to LIVE-ENTRY-POINT-SURFACE.tsv)

Governing rule: RAC-LIVE-01. Machine-readable twin:
`LIVE-ENTRY-POINT-SURFACE.tsv` (exactly one authoritative row per model
operation â€” 12 rows). All facts are extracted and marker-validated at the
pinned commit by `tools/extract-sources.py` + `tools/entry-points-data.py`
and committed in `SOURCE-SURFACE.json` (`entry_points`: symbol, path,
start/end line, visibility, cfg, exact parameters, return type,
`production_available`, success forms, error exits, state reads, ordered
writes, replay branches, source blob).

## Production-available vs blocked

- **11 of 12 operations map to production-available live entry points**
  (no `#[cfg]` gating): `bind_process` (server.rs:110-128),
  `cleanup_process` (server.rs:3671-3779), `create_context`
  (security.rs:506-526), `remove_security_context` (server.rs:2408-2438),
  `handle_offer_handle` â†’ `offer_delegated_handle_with_request`
  (server.rs:4915-4956 / 2660-2823) and `offer_moved_handle_with_request`
  (2848-2959), `handle_claim_handle` â†’ `claim_handle_delivery`
  (4958-4982 / 3266-3366 incl. `replay_claimed_handle`,
  `claim_copied_handle` 3368-3490, `claim_moved_handle` 3492-3610),
  `handle_cancel_handle` â†’ `cancel_handle_delivery`/`cancel_moved_handle`
  (4984-5005 / 3062-3157 / 3198-3264), `bind_process_context`
  (security.rs:694-715), `update_process_credentials` (server.rs:2240-2246),
  `revoke_security_context` â†’ `bump_epoch` (server.rs:2386-2393 /
  security.rs:623-639).
- **1 operation is blocked**: InsertHandle â†’ `implementation_dependency
  = BLOCKED-ON-LIVE-SURFACE`.

## Test-only methods are NOT production surfaces

Verifier C18 enforces, from the committed SOURCE-SURFACE:

- `VfsClient::register_handle_as_fd` (client.rs:940-951) is
  `#[cfg(test)]`, `production_available = false`. It takes
  `(handle, flags, mode)` â€” NO pid, rights or object parameter â€” creates
  ONLY a client-side FD (`fd_table.allocate`), establishes NO server
  OpenFileEntry, driver state, delegation or ownership, and returns
  `InvalidFd`/`AlreadyExists` only. It MUST NOT be used as the complete
  live InsertHandle operation.
- `VfsClient::set_next_request_id` (client.rs:925-927) is `#[cfg(test)]`,
  `production_available = false`. It is NOT the production request-ID
  interface; D4-IF-007 freezes the production-visible future interface.

## InsertHandle — frozen future production fixture transaction (V3C.R3)

The contract freezes exactly one future surface (not implemented; no authorization to implement), with every mutated owner explicit:

```rust
pub fn install_handle<T: VfsTransport>(
    &mut self,
    server: &mut VfsServer,
    client: &mut VfsClient<T>,
    ids: &mut dyn ValidationVfsIdRegistry,
    pid: ProcessId,
    model_object: ModelObjectId,
    rights: VfsRights,
    flags: OpenFlags,
    mode: FileMode,
) -> VfsResult<ValidationFixtureInstall>
```

- receiver/participants: `ValidationVfsFixtureHarness`, `VfsServer`, `VfsClient<T>`, and `ValidationVfsIdRegistry`, all exclusively borrowed;
- `model_object` resolves to a fixture/node identity before mutation and is part of duplicate detection `(pid, model_object)` (D4-IF-010);
- prepare reserves server, driver, client-FD and registry resources; the last fallible step is client FD allocation;
- ordered commits are driver handle, server `OpenFileEntry`, client FD table, then D4 registrations; every partial state has reverse compensation;
- success returns live `VfsHandle`, `FileDescriptor`, and normalized object identity; duplicate installation returns `AlreadyExists` with no new owner writes;
- rollback is `REQUIRES-INSTRUMENTATION`; the surface remains `BLOCKED-ON-LIVE-SURFACE` and `register_handle_as_fd` is forbidden as a substitute.

## Verification obligations

LE-01..LE-12 per TSV row (rebind idempotence; cleanup complete-success
precondition; context id recording; Busy/NotFound behavior; the
test-only-surface prohibition; offer replay identity + mismatch;
pending-move AlreadyExists; claim terminal replay; cancel NotFound-class;
bind/update/epoch behavior).
